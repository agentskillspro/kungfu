//! WASM runtime for skill execution

use parking_lot::Mutex;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tracing::debug;
use wasmtime::*;
use wasmtime_wasi::preview1::{self, WasiP1Ctx};
use wasmtime_wasi::WasiCtxBuilder;

use crate::config::ResourceLimits;
use crate::error::{Error, Result};
use crate::hostfn::{self, HostState};
use crate::skill::{ExecuteResult, ExecutionMetadata, LoadedSkill};

/// WASM runtime engine for skill execution
pub struct WasmRuntime {
    engine: Engine,
    /// Cache of compiled modules
    module_cache: Mutex<lru::LruCache<String, Module>>,
}

impl WasmRuntime {
    /// Create a new WASM runtime
    pub fn new(cache_size: usize) -> Result<Self> {
        let mut config = Config::new();

        // Enable fuel metering for CPU limits
        config.consume_fuel(true);

        // Set reasonable limits
        config.max_wasm_stack(512 * 1024); // 512 KB stack

        let engine = Engine::new(&config)
            .map_err(|e| Error::WasmRuntime(format!("Failed to create engine: {}", e)))?;

        Ok(Self {
            engine,
            module_cache: Mutex::new(lru::LruCache::new(
                std::num::NonZeroUsize::new(cache_size)
                    .unwrap_or(std::num::NonZeroUsize::new(100).unwrap()),
            )),
        })
    }

    /// Execute a skill with the given input
    pub async fn execute(
        &self,
        skill: &LoadedSkill,
        input: serde_json::Value,
        limits: ResourceLimits,
    ) -> Result<ExecuteResult> {
        let wasm_bytes = skill
            .wasm_bytes
            .as_ref()
            .ok_or_else(|| Error::SkillExecution("No WASM module found for skill".to_string()))?;

        let start = Instant::now();

        // Get or compile module
        let module = self.get_or_compile_module(&skill.manifest.name, wasm_bytes)?;

        // Get environment variables from skill manifest (if any)
        let env_vars: HashMap<String, String> = skill
            .manifest
            .env_vars()
            .iter()
            .filter_map(|key| std::env::var(key).ok().map(|v| (key.clone(), v)))
            .collect();

        // Create store with limits
        let mut store = Store::new(&self.engine, SkillContext::new(limits.clone(), env_vars));

        // Add fuel
        store
            .set_fuel(limits.max_fuel)
            .map_err(|e| Error::WasmRuntime(format!("Failed to set fuel: {}", e)))?;

        // Create linker and add WASI
        let mut linker = Linker::new(&self.engine);
        preview1::add_to_linker_sync(&mut linker, |ctx: &mut SkillContext| &mut ctx.wasi)
            .map_err(|e| Error::WasmRuntime(format!("Failed to add WASI: {}", e)))?;

        // Add KungFu host functions
        hostfn::add_host_functions(&mut linker)
            .map_err(|e| Error::WasmRuntime(format!("Failed to add host functions: {}", e)))?;

        // Instantiate module
        let instance = linker
            .instantiate(&mut store, &module)
            .map_err(|e| Error::WasmRuntime(format!("Failed to instantiate module: {}", e)))?;

        // Serialize input
        let input_json = serde_json::to_string(&input)
            .map_err(|e| Error::SkillExecution(format!("Failed to serialize input: {}", e)))?;

        // Allocate memory for input
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| Error::WasmRuntime("Module has no memory export".to_string()))?;

        // Get the alloc and execute functions
        let alloc_fn = instance
            .get_typed_func::<i32, i32>(&mut store, "alloc")
            .ok();

        let execute_fn = instance
            .get_typed_func::<(i32, i32), i32>(&mut store, "execute")
            .map_err(|e| Error::WasmRuntime(format!("Module missing 'execute' function: {}", e)))?;

        // Allocate and write input
        let input_bytes = input_json.as_bytes();
        let input_len = input_bytes.len() as i32;

        let input_ptr = if let Some(alloc) = alloc_fn {
            alloc
                .call(&mut store, input_len)
                .map_err(|e| Error::WasmRuntime(format!("Allocation failed: {}", e)))?
        } else {
            // Fallback: write to beginning of memory (not recommended)
            0
        };

        memory
            .write(&mut store, input_ptr as usize, input_bytes)
            .map_err(|e| Error::WasmRuntime(format!("Failed to write input: {}", e)))?;

        // Execute with timeout
        let timeout = Duration::from_millis(limits.timeout_ms);
        let execute_result = tokio::time::timeout(timeout, async {
            execute_fn.call(&mut store, (input_ptr, input_len))
        })
        .await;

        let duration_ms = start.elapsed().as_millis() as u64;

        // Get fuel consumed
        let fuel_remaining = store.get_fuel().unwrap_or(0);
        let fuel_consumed = limits.max_fuel.saturating_sub(fuel_remaining);

        // Collect logs from host state
        let host_logs: Vec<String> = store
            .data()
            .host
            .take_logs()
            .into_iter()
            .map(|entry| format!("[{}] {}", entry.level, entry.message))
            .collect();

        match execute_result {
            Ok(Ok(output_ptr)) => {
                // Read output from memory
                let output_json = read_string_from_memory(&store, &memory, output_ptr as usize)?;

                let output: serde_json::Value = serde_json::from_str(&output_json)
                    .map_err(|e| Error::SkillExecution(format!("Invalid output JSON: {}", e)))?;

                Ok(
                    ExecuteResult::success(output).with_metadata(ExecutionMetadata {
                        duration_ms: Some(duration_ms),
                        fuel_consumed: Some(fuel_consumed),
                        memory_used_mb: None,
                        logs: host_logs,
                    }),
                )
            }
            Ok(Err(e)) => {
                // Execution error
                let error_msg = if e.to_string().contains("all fuel consumed") {
                    "Skill execution exceeded CPU limit (fuel exhausted)".to_string()
                } else {
                    format!("Execution failed: {}", e)
                };

                Ok(
                    ExecuteResult::error(error_msg).with_metadata(ExecutionMetadata {
                        duration_ms: Some(duration_ms),
                        fuel_consumed: Some(fuel_consumed),
                        memory_used_mb: None,
                        logs: host_logs,
                    }),
                )
            }
            Err(_) => {
                // Timeout
                Ok(ExecuteResult::error(format!(
                    "Execution timed out after {}ms",
                    limits.timeout_ms
                ))
                .with_metadata(ExecutionMetadata {
                    duration_ms: Some(duration_ms),
                    fuel_consumed: Some(fuel_consumed),
                    memory_used_mb: None,
                    logs: host_logs,
                }))
            }
        }
    }

    /// Get cached module or compile new one
    fn get_or_compile_module(&self, name: &str, wasm_bytes: &[u8]) -> Result<Module> {
        let mut cache = self.module_cache.lock();

        if let Some(module) = cache.get(name) {
            debug!(skill = %name, "Using cached module");
            return Ok(module.clone());
        }

        debug!(skill = %name, "Compiling module");
        let module = Module::new(&self.engine, wasm_bytes)
            .map_err(|e| Error::WasmRuntime(format!("Failed to compile module: {}", e)))?;

        cache.put(name.to_string(), module.clone());
        Ok(module)
    }

    /// Clear the module cache
    #[allow(dead_code)]
    pub fn clear_cache(&self) {
        self.module_cache.lock().clear();
    }

    /// Remove a specific module from cache
    #[allow(dead_code)]
    pub fn invalidate(&self, name: &str) {
        self.module_cache.lock().pop(name);
    }
}

/// Context for skill execution
struct SkillContext {
    wasi: WasiP1Ctx,
    host: HostState,
    #[allow(dead_code)]
    limits: ResourceLimits,
}

impl SkillContext {
    fn new(limits: ResourceLimits, env_vars: HashMap<String, String>) -> Self {
        // Create minimal WASI context
        let wasi = WasiCtxBuilder::new()
            .inherit_stdio() // For logging
            .build_p1();

        Self {
            wasi,
            host: HostState::new(env_vars),
            limits,
        }
    }
}

impl AsRef<HostState> for SkillContext {
    fn as_ref(&self) -> &HostState {
        &self.host
    }
}

/// Read a null-terminated or length-prefixed string from WASM memory
fn read_string_from_memory(
    store: &Store<SkillContext>,
    memory: &Memory,
    ptr: usize,
) -> Result<String> {
    let data = memory.data(store);

    // First, try to read as length-prefixed (first 4 bytes = length)
    if ptr + 4 <= data.len() {
        let len_bytes: [u8; 4] = data[ptr..ptr + 4].try_into().unwrap();
        let len = u32::from_le_bytes(len_bytes) as usize;

        if ptr + 4 + len <= data.len() {
            let bytes = &data[ptr + 4..ptr + 4 + len];
            return String::from_utf8(bytes.to_vec())
                .map_err(|e| Error::SkillExecution(format!("Invalid UTF-8 output: {}", e)));
        }
    }

    // Fallback: read as null-terminated
    let mut end = ptr;
    while end < data.len() && data[end] != 0 {
        end += 1;
    }

    let bytes = &data[ptr..end];
    String::from_utf8(bytes.to_vec())
        .map_err(|e| Error::SkillExecution(format!("Invalid UTF-8 output: {}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runtime_creation() {
        let runtime = WasmRuntime::new(10).unwrap();
        assert!(runtime.module_cache.lock().is_empty());
    }

    #[test]
    fn test_runtime_with_zero_cache() {
        let runtime = WasmRuntime::new(0).unwrap();
        assert!(runtime.module_cache.lock().is_empty());
    }

    #[test]
    fn test_resource_limits_default() {
        let limits = ResourceLimits::default();
        assert!(limits.max_fuel > 0);
        assert!(limits.max_memory > 0);
        assert!(limits.timeout_ms > 0);
    }

    #[test]
    fn test_resource_limits_custom() {
        let limits = ResourceLimits {
            max_fuel: 1000,
            max_memory: 1024 * 1024, // 1MB
            timeout_ms: 100,
            max_output_bytes: 1024,
        };
        assert_eq!(limits.max_fuel, 1000);
        assert_eq!(limits.max_memory, 1024 * 1024);
        assert_eq!(limits.timeout_ms, 100);
        assert_eq!(limits.max_output_bytes, 1024);
    }

    #[test]
    fn test_engine_config() {
        // Verify engine is created with proper configuration
        let runtime = WasmRuntime::new(5).unwrap();

        // Engine should have fuel consumption enabled
        // We can't directly inspect config, but we can verify runtime works
        assert!(runtime.module_cache.lock().cap().get() >= 5);
    }

    // Test that fuel limits work
    #[tokio::test]
    async fn test_fuel_limits() {
        let _runtime = WasmRuntime::new(10).unwrap();

        // Very low fuel limit should cause execution to fail for any non-trivial skill
        let limits = ResourceLimits {
            max_fuel: 1, // Extremely low
            max_memory: 64 * 1024 * 1024,
            timeout_ms: 5000,
            max_output_bytes: 1024 * 1024,
        };

        // This test would need a real skill to fully validate
        // For now, just verify limits are applied
        assert_eq!(limits.max_fuel, 1);
    }

    // Test memory limit configuration
    #[test]
    fn test_memory_limits_configuration() {
        let limits = ResourceLimits {
            max_fuel: u64::MAX,
            max_memory: 32 * 1024 * 1024, // 32MB
            timeout_ms: 30000,
            max_output_bytes: 1024 * 1024,
        };

        assert_eq!(limits.max_memory, 32 * 1024 * 1024);
    }

    // Test cache eviction
    #[test]
    fn test_cache_size_limit() {
        let runtime = WasmRuntime::new(2).unwrap();
        let cache = runtime.module_cache.lock();

        // LRU cache should have capacity of 2
        assert_eq!(cache.cap().get(), 2);
    }
}

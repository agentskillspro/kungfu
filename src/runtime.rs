//! WASM runtime for skill execution
//!
//! Every execution gets its own store with three independent limits:
//! - fuel (instruction budget),
//! - an epoch deadline (wall-clock timeout that interrupts running guest
//!   code, driven by a background ticker thread), and
//! - a memory limiter (linear memory / table growth caps).
//!
//! Guest code runs on a blocking thread so a busy skill never stalls the
//! async server.

use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tracing::debug;
use wasmtime::*;
use wasmtime_wasi::p1::{self, WasiP1Ctx};
use wasmtime_wasi::p2::pipe::MemoryOutputPipe;
use wasmtime_wasi::WasiCtxBuilder;

use crate::config::{ResourceLimits, RuntimeConfig};
use crate::error::{Error, Result};
use crate::hostfn::{self, HostState, NetworkPolicy};
use crate::skill::{ExecuteResult, ExecutionMetadata, LoadedSkill};

/// How often the epoch ticker advances. Timeouts are rounded up to this.
const EPOCH_TICK: Duration = Duration::from_millis(10);

/// WASM runtime engine for skill execution
pub struct WasmRuntime {
    engine: Engine,
    /// Compiled modules keyed by skill name + content hash, so an edited
    /// module is recompiled instead of served stale from the cache.
    module_cache: Mutex<lru::LruCache<String, Module>>,
    /// Operator ceiling for skill network access ("none" disables it)
    network_access: String,
    /// Let skills reach private/loopback/link-local addresses
    allow_private_network: bool,
    /// Host environment variables skills may read (if they also declare them)
    env_allowlist: Vec<String>,
}

impl WasmRuntime {
    /// Create a new WASM runtime
    pub fn new(runtime_config: &RuntimeConfig) -> Result<Self> {
        let mut config = Config::new();

        // CPU budget and wall-clock interruption
        config.consume_fuel(true);
        config.epoch_interruption(true);

        // Set reasonable limits
        config.max_wasm_stack(512 * 1024); // 512 KB stack

        let engine = Engine::new(&config)
            .map_err(|e| Error::WasmRuntime(format!("Failed to create engine: {}", e)))?;

        // Advance the epoch until the engine is dropped.
        let weak = engine.weak();
        std::thread::Builder::new()
            .name("kungfu-epoch".into())
            .spawn(move || loop {
                std::thread::sleep(EPOCH_TICK);
                match weak.upgrade() {
                    Some(engine) => engine.increment_epoch(),
                    None => break,
                }
            })
            .map_err(|e| Error::WasmRuntime(format!("Failed to start epoch ticker: {}", e)))?;

        Ok(Self {
            engine,
            module_cache: Mutex::new(lru::LruCache::new(
                std::num::NonZeroUsize::new(runtime_config.cache_size)
                    .unwrap_or(std::num::NonZeroUsize::new(100).unwrap()),
            )),
            network_access: runtime_config.network_access.clone(),
            allow_private_network: runtime_config.allow_private_network,
            env_allowlist: runtime_config.env_allowlist.clone(),
        })
    }

    /// The network policy a skill runs under: it must declare network access
    /// (`capabilities.http` or `network = "outbound"|"full"`) *and* the
    /// operator must not have set `[runtime] network_access = "none"`.
    fn network_policy(&self, skill: &LoadedSkill) -> NetworkPolicy {
        let caps = &skill.manifest.capabilities;
        let declared = caps.http || matches!(caps.network.as_str(), "outbound" | "full");
        NetworkPolicy {
            allowed: declared && self.network_access != "none",
            allowed_hosts: caps.allowed_hosts.clone(),
            allow_private: self.allow_private_network,
        }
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

        let module = self
            .get_or_compile_module(&skill.manifest.name, wasm_bytes.clone())
            .await?;

        // A variable reaches the skill only if the skill declares it and the
        // operator allowlisted it in `[runtime] env_allowlist`.
        let env_vars: HashMap<String, String> = skill
            .manifest
            .env_vars()
            .iter()
            .filter(|key| self.env_allowlist.iter().any(|allowed| allowed == *key))
            .filter_map(|key| std::env::var(key).ok().map(|v| (key.clone(), v)))
            .collect();

        let input_json = serde_json::to_string(&input)
            .map_err(|e| Error::SkillExecution(format!("Failed to serialize input: {}", e)))?;

        let engine = self.engine.clone();
        let network = self.network_policy(skill);
        let handle = tokio::runtime::Handle::current();

        tokio::task::spawn_blocking(move || {
            run_module(
                &engine, &module, input_json, limits, env_vars, network, handle,
            )
        })
        .await
        .map_err(|e| Error::WasmRuntime(format!("Execution task failed: {}", e)))?
    }

    /// Get cached module or compile new one. Compilation runs on a blocking
    /// thread without holding the cache lock, so it never stalls the async
    /// runtime or other skills' lookups.
    async fn get_or_compile_module(&self, name: &str, wasm_bytes: Vec<u8>) -> Result<Module> {
        let key = format!("{}:{}", name, hex::encode(Sha256::digest(&wasm_bytes)));
        if let Some(module) = self.module_cache.lock().get(&key) {
            debug!(skill = %name, "Using cached module");
            return Ok(module.clone());
        }

        debug!(skill = %name, "Compiling module");
        let engine = self.engine.clone();
        let module = tokio::task::spawn_blocking(move || Module::new(&engine, &wasm_bytes))
            .await
            .map_err(|e| Error::WasmRuntime(format!("Compilation task failed: {}", e)))?
            .map_err(|e| Error::WasmRuntime(format!("Failed to compile module: {}", e)))?;

        self.module_cache.lock().put(key, module.clone());
        Ok(module)
    }

    /// Clear the module cache
    #[allow(dead_code)]
    pub fn clear_cache(&self) {
        self.module_cache.lock().clear();
    }
}

/// Instantiate and run a module to completion on the current (blocking)
/// thread.
fn run_module(
    engine: &Engine,
    module: &Module,
    input_json: String,
    limits: ResourceLimits,
    env_vars: HashMap<String, String>,
    network: NetworkPolicy,
    handle: tokio::runtime::Handle,
) -> Result<ExecuteResult> {
    let start = Instant::now();

    let stdout = MemoryOutputPipe::new(limits.max_output_bytes);
    let stderr = MemoryOutputPipe::new(limits.max_output_bytes);
    // No preopened directories, no args, no host environment and no
    // sockets: the skill's only way out is kungfu's own host functions
    // (which enforce the network policy). The socket switches are off by
    // default too, but are set here so a WASI default change can't open them.
    let wasi = WasiCtxBuilder::new()
        .stdout(stdout.clone())
        .stderr(stderr.clone())
        .allow_tcp(false)
        .allow_udp(false)
        .allow_ip_name_lookup(false)
        .build_p1();

    let store_limits = StoreLimitsBuilder::new()
        .memory_size(limits.max_memory)
        .table_elements(100_000)
        .instances(1)
        .trap_on_grow_failure(true)
        .build();

    let mut store = Store::new(
        engine,
        SkillContext {
            wasi,
            host: HostState::new(
                env_vars,
                network,
                handle,
                start + Duration::from_millis(limits.timeout_ms),
            ),
            limits: store_limits,
        },
    );
    store.limiter(|ctx| &mut ctx.limits);
    store
        .set_fuel(limits.max_fuel)
        .map_err(|e| Error::WasmRuntime(format!("Failed to set fuel: {}", e)))?;
    let ticks = limits
        .timeout_ms
        .div_ceil(EPOCH_TICK.as_millis() as u64)
        .max(1);
    store.set_epoch_deadline(ticks);
    store.epoch_deadline_trap();

    let mut linker = Linker::new(engine);
    p1::add_to_linker_sync(&mut linker, |ctx: &mut SkillContext| &mut ctx.wasi)
        .map_err(|e| Error::WasmRuntime(format!("Failed to add WASI: {}", e)))?;
    hostfn::add_host_functions(&mut linker)
        .map_err(|e| Error::WasmRuntime(format!("Failed to add host functions: {}", e)))?;

    let outcome = (|| -> std::result::Result<String, wasmtime::Error> {
        let instance = linker.instantiate(&mut store, module)?;
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| wasmtime::Error::msg("module has no memory export"))?;
        let alloc_fn = instance
            .get_typed_func::<i32, i32>(&mut store, "alloc")
            .ok();
        let execute_fn = instance
            .get_typed_func::<(i32, i32), i32>(&mut store, "execute")
            .map_err(|e| {
                wasmtime::Error::msg(format!("module missing 'execute' function: {}", e))
            })?;

        let input_bytes = input_json.as_bytes();
        let input_len = i32::try_from(input_bytes.len())
            .map_err(|_| wasmtime::Error::msg("input too large"))?;
        let input_ptr = match alloc_fn {
            Some(alloc) => alloc.call(&mut store, input_len)?,
            None => 0, // legacy modules read input from the start of memory
        };
        memory.write(&mut store, input_ptr as usize, input_bytes)?;

        let output_ptr = execute_fn.call(&mut store, (input_ptr, input_len))?;
        read_string_from_memory(&store, &memory, output_ptr, limits.max_output_bytes)
            .map_err(|e| wasmtime::Error::msg(e.to_string()))
    })();

    let duration_ms = start.elapsed().as_millis() as u64;
    let fuel_consumed = limits
        .max_fuel
        .saturating_sub(store.get_fuel().unwrap_or(0));

    let mut logs: Vec<String> = store
        .data()
        .host
        .take_logs()
        .into_iter()
        .map(|entry| format!("[{}] {}", entry.level, entry.message))
        .collect();
    for (stream, pipe) in [("stdout", &stdout), ("stderr", &stderr)] {
        let text = String::from_utf8_lossy(&pipe.contents()).into_owned();
        logs.extend(text.lines().map(|line| format!("[{}] {}", stream, line)));
    }

    let metadata = ExecutionMetadata {
        duration_ms: Some(duration_ms),
        fuel_consumed: Some(fuel_consumed),
        memory_used_mb: None,
        logs,
    };

    match outcome {
        Ok(output_json) => {
            let output: serde_json::Value = serde_json::from_str(&output_json)
                .map_err(|e| Error::SkillExecution(format!("Invalid output JSON: {}", e)))?;
            Ok(ExecuteResult::success(output).with_metadata(metadata))
        }
        Err(e) => {
            let message = match e.downcast_ref::<Trap>() {
                Some(Trap::OutOfFuel) => {
                    "Skill execution exceeded CPU limit (fuel exhausted)".to_string()
                }
                Some(Trap::Interrupt) => {
                    format!("Execution timed out after {}ms", limits.timeout_ms)
                }
                _ if format!("{:#}", e).contains("forcing trap when growing memory") => format!(
                    "Skill exceeded memory limit ({} MB)",
                    limits.max_memory / 1024 / 1024
                ),
                _ => format!("Execution failed: {:#}", e),
            };
            Ok(ExecuteResult::error(message).with_metadata(metadata))
        }
    }
}

/// Context for skill execution
struct SkillContext {
    wasi: WasiP1Ctx,
    host: HostState,
    limits: StoreLimits,
}

impl AsRef<HostState> for SkillContext {
    fn as_ref(&self) -> &HostState {
        &self.host
    }
}

/// Read the skill's output from WASM memory: a 4-byte little-endian length
/// prefix followed by that many bytes, or (legacy) a NUL-terminated string.
/// Every offset is bounds-checked; a bad pointer is an error, not a panic.
fn read_string_from_memory(
    store: &Store<SkillContext>,
    memory: &Memory,
    ptr: i32,
    max_len: usize,
) -> Result<String> {
    let data = memory.data(store);
    let ptr = usize::try_from(ptr)
        .ok()
        .filter(|p| *p < data.len())
        .ok_or_else(|| Error::SkillExecution("Output pointer is out of bounds".to_string()))?;

    if let Some(len_bytes) = data.get(ptr..ptr + 4) {
        let len = u32::from_le_bytes(len_bytes.try_into().unwrap()) as usize;
        if len <= max_len {
            if let Some(bytes) = ptr
                .checked_add(4 + len)
                .and_then(|end| data.get(ptr + 4..end))
            {
                if let Ok(text) = std::str::from_utf8(bytes) {
                    return Ok(text.to_string());
                }
            }
        }
    }

    // Fallback: NUL-terminated
    let tail = &data[ptr..];
    let end = tail
        .iter()
        .take(max_len)
        .position(|b| *b == 0)
        .ok_or_else(|| {
            Error::SkillExecution("Output is not terminated or too large".to_string())
        })?;
    String::from_utf8(tail[..end].to_vec())
        .map_err(|e| Error::SkillExecution(format!("Invalid UTF-8 output: {}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skill::{parse_frontmatter, RuntimeType};

    fn wat_skill(wat: &str) -> LoadedSkill {
        let (manifest, instructions) =
            parse_frontmatter("---\nname: wat-test\ndescription: test module\n---\nbody").unwrap();
        LoadedSkill {
            manifest,
            path: std::env::temp_dir(),
            runtime_type: RuntimeType::Wasm,
            wasm_bytes: Some(wat.as_bytes().to_vec()), // wasmtime accepts WAT text
            scripts: Vec::new(),
            all_dependencies: Vec::new(),
            declared_limits: Default::default(),
            instructions,
        }
    }

    fn limits(timeout_ms: u64, max_memory: usize) -> ResourceLimits {
        ResourceLimits {
            max_fuel: u64::MAX / 2,
            max_memory,
            timeout_ms,
            max_output_bytes: 1024 * 1024,
        }
    }

    const ECHO_WAT: &str = r#"(module
        (memory (export "memory") 1)
        (data (i32.const 2048) "\0b\00\00\00{\"ok\":true}")
        (func (export "alloc") (param i32) (result i32) (i32.const 1024))
        (func (export "execute") (param i32 i32) (result i32) (i32.const 2048)))"#;

    fn runtime() -> WasmRuntime {
        WasmRuntime::new(&RuntimeConfig::default()).unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn executes_module() {
        let result = runtime()
            .execute(
                &wat_skill(ECHO_WAT),
                serde_json::json!({"x": 1}),
                limits(5_000, 64 << 20),
            )
            .await
            .unwrap();
        assert_eq!(result.status, "ok", "{:?}", result.error);
        assert_eq!(result.output, Some(serde_json::json!({"ok": true})));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn infinite_loop_times_out() {
        let wat = r#"(module
            (memory (export "memory") 1)
            (func (export "execute") (param i32 i32) (result i32)
                (loop $l (br $l)) (i32.const 0)))"#;
        let started = Instant::now();
        let result = runtime()
            .execute(
                &wat_skill(wat),
                serde_json::json!({}),
                limits(200, 64 << 20),
            )
            .await
            .unwrap();
        assert_eq!(result.status, "error");
        assert!(
            result.error.as_deref().unwrap_or("").contains("timed out"),
            "{:?}",
            result.error
        );
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn memory_limit_is_enforced() {
        // Grows by 256 pages (16 MB) against a 4 MB limit.
        let wat = r#"(module
            (memory (export "memory") 1)
            (func (export "execute") (param i32 i32) (result i32)
                (drop (memory.grow (i32.const 256))) (i32.const 0)))"#;
        let result = runtime()
            .execute(
                &wat_skill(wat),
                serde_json::json!({}),
                limits(5_000, 4 << 20),
            )
            .await
            .unwrap();
        assert_eq!(result.status, "error");
        assert!(
            result
                .error
                .as_deref()
                .unwrap_or("")
                .contains("memory limit"),
            "{:?}",
            result.error
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn bad_output_pointer_is_an_error_not_a_panic() {
        let wat = r#"(module
            (memory (export "memory") 1)
            (func (export "execute") (param i32 i32) (result i32) (i32.const -8)))"#;
        let result = runtime()
            .execute(
                &wat_skill(wat),
                serde_json::json!({}),
                limits(5_000, 64 << 20),
            )
            .await
            .unwrap();
        assert_eq!(result.status, "error");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn wasi_has_no_filesystem_or_sockets() {
        // fd 3 would be the first preopened directory or socket. There are
        // none, so each call must fail (non-zero errno) rather than reach
        // the host: list a preopen, open /etc/passwd (rights: fd_read),
        // accept a connection.
        let wat = r#"(module
            (import "wasi_snapshot_preview1" "fd_prestat_get"
                (func $prestat (param i32 i32) (result i32)))
            (import "wasi_snapshot_preview1" "path_open"
                (func $open (param i32 i32 i32 i32 i32 i64 i64 i32 i32) (result i32)))
            (import "wasi_snapshot_preview1" "sock_accept"
                (func $accept (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 512) "/etc/passwd")
            (data (i32.const 2048) "\0f\00\00\00{\"denied\":true}")
            (data (i32.const 3072) "\10\00\00\00{\"denied\":false}")
            (func (export "execute") (param i32 i32) (result i32)
                (if (result i32)
                    (i32.and
                        (i32.and
                            (i32.ne (call $prestat (i32.const 3) (i32.const 0)) (i32.const 0))
                            (i32.ne
                                (call $open (i32.const 3) (i32.const 0) (i32.const 512)
                                    (i32.const 11) (i32.const 0) (i64.const 2)
                                    (i64.const 0) (i32.const 0) (i32.const 64))
                                (i32.const 0)))
                        (i32.ne (call $accept (i32.const 3) (i32.const 0) (i32.const 64))
                            (i32.const 0)))
                    (then (i32.const 2048))
                    (else (i32.const 3072)))))"#;
        let result = runtime()
            .execute(
                &wat_skill(wat),
                serde_json::json!({}),
                limits(5_000, 64 << 20),
            )
            .await
            .unwrap();
        assert_eq!(result.status, "ok", "{:?}", result.error);
        assert_eq!(result.output, Some(serde_json::json!({"denied": true})));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn guest_logging_is_bounded() {
        // 1000 x 60 KB log calls: without a budget that's 60 MB on the host.
        let wat = r#"(module
            (import "kungfu" "log_info" (func $log (param i32 i32)))
            (memory (export "memory") 1)
            (data (i32.const 2048) "\02\00\00\00{}")
            (func (export "execute") (param i32 i32) (result i32)
                (local $i i32)
                (loop $l
                    (call $log (i32.const 0) (i32.const 60000))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br_if $l (i32.lt_u (local.get $i) (i32.const 1000))))
                (i32.const 2048)))"#;
        let result = runtime()
            .execute(
                &wat_skill(wat),
                serde_json::json!({}),
                limits(10_000, 64 << 20),
            )
            .await
            .unwrap();
        let logs = result.metadata.logs;
        let total: usize = logs.iter().map(|l| l.len()).sum();
        assert!(total < 300 * 1024, "kept {total} bytes of logs");
        assert!(logs.last().unwrap().contains("log limit reached"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn edited_module_is_recompiled() {
        let rt = runtime();
        let bytes = ECHO_WAT.as_bytes().to_vec();
        rt.get_or_compile_module("same-name", bytes.clone())
            .await
            .unwrap();
        rt.get_or_compile_module("same-name", bytes).await.unwrap();
        assert_eq!(rt.module_cache.lock().len(), 1);
        let other = ECHO_WAT.replace("2048", "3072").into_bytes();
        rt.get_or_compile_module("same-name", other).await.unwrap();
        assert_eq!(rt.module_cache.lock().len(), 2);
    }

    #[test]
    fn test_runtime_creation() {
        let runtime = WasmRuntime::new(&RuntimeConfig {
            cache_size: 10,
            ..Default::default()
        })
        .unwrap();
        assert!(runtime.module_cache.lock().is_empty());
    }

    #[test]
    fn test_runtime_with_zero_cache() {
        let runtime = WasmRuntime::new(&RuntimeConfig {
            cache_size: 0,
            ..Default::default()
        })
        .unwrap();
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
    fn test_engine_config() {
        // Verify engine is created with proper configuration
        let runtime = WasmRuntime::new(&RuntimeConfig {
            cache_size: 5,
            ..Default::default()
        })
        .unwrap();

        // Engine should have fuel consumption enabled
        // We can't directly inspect config, but we can verify runtime works
        assert!(runtime.module_cache.lock().cap().get() >= 5);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn fuel_limit_stops_execution() {
        let wat = r#"(module
            (memory (export "memory") 1)
            (func (export "execute") (param i32 i32) (result i32)
                (loop $l (br $l)) (i32.const 0)))"#;
        let mut l = limits(30_000, 64 << 20);
        l.max_fuel = 100_000;
        let result = runtime()
            .execute(&wat_skill(wat), serde_json::json!({}), l)
            .await
            .unwrap();
        assert!(
            result.error.as_deref().unwrap_or("").contains("fuel"),
            "{:?}",
            result.error
        );
    }

    // Test cache eviction
    #[test]
    fn test_cache_size_limit() {
        let runtime = WasmRuntime::new(&RuntimeConfig {
            cache_size: 2,
            ..Default::default()
        })
        .unwrap();
        let cache = runtime.module_cache.lock();

        // LRU cache should have capacity of 2
        assert_eq!(cache.cap().get(), 2);
    }
}

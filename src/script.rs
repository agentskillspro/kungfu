//! Script executor for Claude Skills native script execution
//!
//! Executes bash and python scripts from the scripts/ directory.
//! This provides full Claude Skills compatibility.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::skill::{ExecuteResult, ExecutionMetadata, LoadedSkill, ScriptType};

/// Execute a script-based skill
pub fn execute_script(
    skill: &LoadedSkill,
    arguments: &serde_json::Value,
    timeout_ms: u64,
) -> Result<ExecuteResult> {
    let start = Instant::now();

    // Find the main script (first .py or .sh in scripts/)
    let main_script = skill
        .scripts
        .first()
        .ok_or_else(|| Error::SkillExecution("No scripts found in skill".to_string()))?;

    // Serialize arguments to JSON for script input
    let input_json = serde_json::to_string(arguments)
        .map_err(|e| Error::SkillExecution(format!("Failed to serialize arguments: {}", e)))?;

    // Build command based on script type
    // Use relative path since we set current_dir to skill.path
    let mut cmd = match main_script.script_type {
        ScriptType::Python => {
            let mut c = Command::new("python3");
            c.arg(&main_script.path); // relative path like "scripts/main.py"
            c
        }
        ScriptType::Bash => {
            let mut c = Command::new("bash");
            c.arg(&main_script.path); // relative path like "scripts/helper.sh"
            c
        }
    };

    // Set up the command
    cmd.current_dir(&skill.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("SKILL_INPUT", &input_json)
        .env("SKILL_NAME", &skill.manifest.name)
        .env("SKILL_PATH", skill.path.to_string_lossy().to_string());

    // Spawn the process
    let mut child = cmd.spawn().map_err(|e| {
        Error::SkillExecution(format!(
            "Failed to execute script '{}': {}. Is {} installed?",
            main_script.path,
            e,
            match main_script.script_type {
                ScriptType::Python => "python3",
                ScriptType::Bash => "bash",
            }
        ))
    })?;

    // Write input to stdin
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(input_json.as_bytes());
    }

    // Wait with timeout
    let timeout = Duration::from_millis(timeout_ms);
    let output = match wait_with_timeout(&mut child, timeout) {
        Ok(output) => output,
        Err(_) => {
            let _ = child.kill();
            return Ok(ExecuteResult::error(format!(
                "Script execution timed out after {}ms",
                timeout_ms
            )));
        }
    };

    let duration_ms = start.elapsed().as_millis() as u64;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    // Collect logs
    let mut logs = Vec::new();
    if !stderr.is_empty() {
        for line in stderr.lines() {
            logs.push(format!("[stderr] {}", line));
        }
    }

    let metadata = ExecutionMetadata {
        duration_ms: Some(duration_ms),
        fuel_consumed: None,
        memory_used_mb: None,
        logs,
    };

    if !output.status.success() {
        let error_msg = if stderr.is_empty() {
            format!("Script exited with code {:?}", output.status.code())
        } else {
            stderr.trim().to_string()
        };
        return Ok(ExecuteResult::error(error_msg).with_metadata(metadata));
    }

    // Try to parse output as JSON
    let output_value: serde_json::Value = if stdout.trim().is_empty() {
        serde_json::json!({ "output": null })
    } else {
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| {
            // If not valid JSON, wrap as string
            serde_json::json!({ "output": stdout.trim() })
        })
    };

    Ok(ExecuteResult::success(output_value).with_metadata(metadata))
}

/// Wait for a child process with timeout
fn wait_with_timeout(
    child: &mut std::process::Child,
    timeout: Duration,
) -> std::io::Result<std::process::Output> {
    let start = Instant::now();

    loop {
        match child.try_wait()? {
            Some(status) => {
                // Process has exited, collect output
                let stdout = child
                    .stdout
                    .take()
                    .map(|mut s| {
                        use std::io::Read;
                        let mut buf = Vec::new();
                        let _ = s.read_to_end(&mut buf);
                        buf
                    })
                    .unwrap_or_default();

                let stderr = child
                    .stderr
                    .take()
                    .map(|mut s| {
                        use std::io::Read;
                        let mut buf = Vec::new();
                        let _ = s.read_to_end(&mut buf);
                        buf
                    })
                    .unwrap_or_default();

                return Ok(std::process::Output {
                    status,
                    stdout,
                    stderr,
                });
            }
            None => {
                if start.elapsed() >= timeout {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "Process timed out",
                    ));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// Check if required dependencies are available
#[allow(dead_code)] // dependency-preflight helper, not yet wired into run/exec
pub fn check_dependencies(skill: &LoadedSkill) -> Vec<(String, bool)> {
    let mut results = Vec::new();

    for dep in &skill.all_dependencies {
        let available = if dep.starts_with("python:") {
            let package = dep.strip_prefix("python:").unwrap();
            check_python_package(package)
        } else if dep.starts_with("system:") {
            let cmd = dep.strip_prefix("system:").unwrap();
            check_system_command(cmd)
        } else {
            false
        };
        results.push((dep.clone(), available));
    }

    results
}

/// Check if a Python package is installed
#[allow(dead_code)] // helper for check_dependencies (see above)
fn check_python_package(package: &str) -> bool {
    Command::new("python3")
        .args(["-c", &format!("import {}", package)])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Check if a system command is available
#[allow(dead_code)] // helper for check_dependencies (see above)
fn check_system_command(cmd: &str) -> bool {
    Command::new("which")
        .arg(cmd)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

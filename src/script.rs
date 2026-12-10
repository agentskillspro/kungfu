//! Script executor for Claude Skills native script execution
//!
//! Executes bash and python scripts from the scripts/ directory.
//! This provides full Claude Skills compatibility.
//!
//! Scripts are NOT sandboxed the way WASM skills are: they run as host
//! processes with the server's privileges. What this module does guarantee is
//! a scrubbed environment (no inherited secrets, no caller-controlled loader
//! or interpreter variables), a hard timeout that kills the process, and
//! bounded output capture that cannot deadlock on a full pipe.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};

use crate::error::{Error, Result};
use crate::skill::{ExecuteResult, ExecutionMetadata, LoadedSkill, ScriptType};

/// Most bytes kept from each of stdout and stderr.
pub const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

/// Host variables a script inherits. Everything else is dropped.
const INHERITED_ENV: &[&str] = &[
    "PATH",
    "HOME",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TZ",
    "TMPDIR",
    "TEMP",
    "TMP",
    "SYSTEMROOT",
];

/// Reject caller-supplied variables that change how the interpreter or the
/// dynamic loader behaves, or that would override what kungfu sets.
pub fn check_env_name(name: &str) -> Result<()> {
    let valid = !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid {
        return Err(Error::Validation(format!(
            "invalid environment variable name: {:?}",
            name
        )));
    }
    let upper = name.to_ascii_uppercase();
    const DENIED_PREFIXES: &[&str] = &[
        "LD_", "DYLD_", "PYTHON", "BASH_", "NODE_", "PERL", "RUBY", "KUNGFU_", "SKILL_", "GCONV",
    ];
    const DENIED: &[&str] = &[
        "PATH",
        "HOME",
        "ENV",
        "SHELLOPTS",
        "BASHOPTS",
        "PS4",
        "IFS",
        "CDPATH",
        "GLOBIGNORE",
        "PROMPT_COMMAND",
        "MALLOC_CONF",
        "HOSTALIASES",
        "LOCPATH",
        "NLSPATH",
    ];
    if DENIED.contains(&upper.as_str()) || DENIED_PREFIXES.iter().any(|p| upper.starts_with(p)) {
        return Err(Error::Validation(format!(
            "environment variable {} is not allowed for scripts",
            name
        )));
    }
    Ok(())
}

/// What a script run produced.
#[derive(Debug)]
pub struct ScriptOutput {
    pub exit_code: Option<i32>,
    pub success: bool,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
}

/// Run `script` (relative to `skill_dir`) with a scrubbed environment plus
/// `env`. Caller-supplied entries in `env` must already have passed
/// [`check_env_name`]; kungfu's own SKILL_* variables are added by the caller.
pub async fn run_script(
    skill_dir: &Path,
    script: &str,
    script_type: ScriptType,
    argv: &[String],
    stdin: &[u8],
    env: &[(String, String)],
    timeout: Duration,
) -> Result<ScriptOutput> {
    let interpreter = match script_type {
        ScriptType::Python => "python3",
        ScriptType::Bash => "bash",
    };

    let mut cmd = tokio::process::Command::new(interpreter);
    if matches!(script_type, ScriptType::Python) {
        // Ignore PYTHON* variables and the user site directory.
        cmd.arg("-E").arg("-s");
    }
    cmd.arg(script)
        .args(argv)
        .current_dir(skill_dir)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // Own process group, so the whole tree can be stopped (see kill_group).
    #[cfg(unix)]
    cmd.process_group(0);
    for key in INHERITED_ENV {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    for (key, value) in env {
        cmd.env(key, value);
    }

    let start = Instant::now();
    let mut child = cmd.spawn().map_err(|e| {
        Error::SkillExecution(format!(
            "Failed to execute script '{}': {}. Is {} installed?",
            script, e, interpreter
        ))
    })?;

    let mut stdin_pipe = child.stdin.take();
    let input = stdin.to_vec();
    let writer = async move {
        if let Some(pipe) = stdin_pipe.as_mut() {
            let _ = pipe.write_all(&input).await;
        }
        drop(stdin_pipe); // close so the script sees EOF
    };
    let stdout = read_capped(child.stdout.take());
    let stderr = read_capped(child.stderr.take());
    let pid = child.id();

    let run = async {
        // When the script exits, stop anything it left running in its
        // process group; that also closes the pipes so the readers finish.
        let wait = async {
            let status = child.wait().await;
            kill_group(pid);
            status
        };
        let ((), stdout, stderr, status) = tokio::join!(writer, stdout, stderr, wait);
        (stdout, stderr, status)
    };

    match tokio::time::timeout(timeout, run).await {
        Ok((stdout, stderr, status)) => {
            let status = status
                .map_err(|e| Error::SkillExecution(format!("Failed to wait for script: {}", e)))?;
            Ok(ScriptOutput {
                exit_code: status.code(),
                success: status.success(),
                timed_out: false,
                stdout,
                stderr,
                duration_ms: start.elapsed().as_millis() as u64,
            })
        }
        Err(_) => {
            // Stop the script and everything it started.
            kill_group(pid);
            let _ = child.start_kill();
            let _ = child.wait().await;
            Ok(ScriptOutput {
                exit_code: None,
                success: false,
                timed_out: true,
                stdout: String::new(),
                stderr: format!("Script execution timed out after {}ms", timeout.as_millis()),
                duration_ms: start.elapsed().as_millis() as u64,
            })
        }
    }
}

/// Kill a script's whole process group (Unix). On other platforms only the
/// script itself is killed, via `kill_on_drop`/`start_kill`.
fn kill_group(pid: Option<u32>) {
    #[cfg(unix)]
    if let Some(pid) = pid.and_then(|p| i32::try_from(p).ok()) {
        // SAFETY: kill(2) with a negative pid signals the process group the
        // script was placed in by process_group(0); no memory is involved.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    #[cfg(not(unix))]
    let _ = pid;
}

/// Read a stream to the end, keeping at most `MAX_OUTPUT_BYTES` (the rest is
/// drained so the child never blocks on a full pipe).
async fn read_capped(stream: Option<impl AsyncRead + Unpin>) -> String {
    let Some(mut stream) = stream else {
        return String::new();
    };
    let mut kept = Vec::new();
    let mut buf = [0u8; 8192];
    let mut truncated = false;
    loop {
        match stream.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let room = MAX_OUTPUT_BYTES.saturating_sub(kept.len());
                kept.extend_from_slice(&buf[..n.min(room)]);
                truncated |= n > room;
            }
        }
    }
    let mut text = String::from_utf8_lossy(&kept).into_owned();
    if truncated {
        text.push_str("\n[output truncated]");
    }
    text
}

/// Execute a script-based skill
pub async fn execute_script(
    skill: &LoadedSkill,
    arguments: &serde_json::Value,
    timeout_ms: u64,
) -> Result<ExecuteResult> {
    // Find the main script (first .py or .sh in scripts/)
    let main_script = skill
        .scripts
        .first()
        .ok_or_else(|| Error::SkillExecution("No scripts found in skill".to_string()))?;

    // Serialize arguments to JSON for script input
    let input_json = serde_json::to_string(arguments)
        .map_err(|e| Error::SkillExecution(format!("Failed to serialize arguments: {}", e)))?;

    let env = vec![
        ("SKILL_INPUT".to_string(), input_json.clone()),
        ("SKILL_NAME".to_string(), skill.manifest.name.clone()),
        (
            "SKILL_PATH".to_string(),
            skill.path.to_string_lossy().into_owned(),
        ),
    ];
    let output = run_script(
        &skill.path,
        &main_script.path,
        main_script.script_type.clone(),
        &[],
        input_json.as_bytes(),
        &env,
        Duration::from_millis(timeout_ms),
    )
    .await?;

    if output.timed_out {
        return Ok(ExecuteResult::error(output.stderr));
    }

    let logs = output
        .stderr
        .lines()
        .map(|line| format!("[stderr] {}", line))
        .collect();
    let metadata = ExecutionMetadata {
        duration_ms: Some(output.duration_ms),
        fuel_consumed: None,
        memory_used_mb: None,
        logs,
    };

    if !output.success {
        let exit = match output.exit_code {
            Some(code) => format!("Script exited with code {}", code),
            None => "Script was terminated by a signal".to_string(),
        };
        // Keep whatever the script said about the failure: its stderr, or a
        // (often JSON) error it printed on stdout.
        let detail = [output.stderr.trim(), output.stdout.trim()]
            .into_iter()
            .find(|t| !t.is_empty())
            .map(|t| format!("{}: {}", exit, t))
            .unwrap_or(exit);
        let mut result = ExecuteResult::error(detail).with_metadata(metadata);
        result.output = serde_json::from_str(output.stdout.trim()).ok();
        return Ok(result);
    }

    // Try to parse output as JSON
    let stdout = output.stdout.trim();
    let output_value: serde_json::Value = if stdout.is_empty() {
        serde_json::json!({ "output": null })
    } else {
        serde_json::from_str(stdout).unwrap_or_else(|_| serde_json::json!({ "output": stdout }))
    };

    Ok(ExecuteResult::success(output_value).with_metadata(metadata))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn alive(pid: i32) -> bool {
        // SAFETY: signal 0 only checks that the process exists.
        unsafe { libc::kill(pid, 0) == 0 }
    }

    async fn spawned_child_pid(script: &str, timeout: Duration) -> (ScriptOutput, i32) {
        let dir = tempfile::tempdir().unwrap();
        let pidfile = dir.path().join("child.pid");
        std::fs::write(
            dir.path().join("s.sh"),
            script.replace("PIDFILE", pidfile.to_str().unwrap()),
        )
        .unwrap();
        let out = run_script(dir.path(), "s.sh", ScriptType::Bash, &[], b"", &[], timeout)
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        let pid: i32 = std::fs::read_to_string(&pidfile)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        (out, pid)
    }

    #[tokio::test]
    async fn timeout_kills_the_whole_process_tree() {
        let (out, child) = spawned_child_pid(
            "sleep 300 &\necho $! > PIDFILE\nsleep 300\n",
            Duration::from_millis(500),
        )
        .await;
        assert!(out.timed_out);
        assert!(
            !alive(child),
            "background child {child} survived the timeout"
        );
    }

    #[tokio::test]
    async fn leftover_children_are_stopped_when_the_script_exits() {
        let started = Instant::now();
        let (out, child) = spawned_child_pid(
            "sleep 300 &\necho $! > PIDFILE\necho done\n",
            Duration::from_secs(20),
        )
        .await;
        assert!(out.success, "{out:?}");
        assert_eq!(out.stdout.trim(), "done");
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "waited for the background child"
        );
        assert!(!alive(child), "background child {child} survived");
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

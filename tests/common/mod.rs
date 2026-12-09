//! Shared harness for tests that run the real `kungfu` binary.
#![allow(dead_code)] // each test crate uses a different subset

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The binary built for this test run (never a stale target/release copy).
pub fn kungfu_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_kungfu"))
}

pub fn repo_path(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

/// Copy a directory tree, skipping build output (`target/`) and VCS dirs.
pub fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == "target" || name == ".git" {
            continue;
        }
        let dest = dst.join(&name);
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

/// A temp skills dir holding copies of the repo's `skills/` fixtures.
pub fn fixture_skills(names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for name in names {
        copy_dir(&repo_path("skills").join(name), &dir.path().join(name));
    }
    dir
}

/// A `kungfu` command isolated from the developer's config and data.
pub fn kungfu(data_dir: &Path) -> Command {
    let mut cmd = Command::new(kungfu_bin());
    cmd.env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", data_dir.join("home"))
        .env("XDG_CONFIG_HOME", data_dir.join("home/.config"))
        .env("KUNGFU_DATA_DIR", data_dir.join("data"))
        .env("KUNGFU_LOG_FORMAT", "json")
        .env(
            "RUST_LOG",
            std::env::var("KUNGFU_TEST_LOG").unwrap_or_else(|_| "info".into()),
        );
    cmd
}

pub struct TestServer {
    child: Child,
    pub base_url: String,
    pub port: u16,
    log: PathBuf,
    _state: tempfile::TempDir,
}

impl TestServer {
    pub fn start(skills_dir: &Path) -> Self {
        Self::start_with(skills_dir, &[], &[])
    }

    /// Start `kungfu serve` and wait until /health answers.
    pub fn start_with(skills_dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Self {
        let state = tempfile::tempdir().unwrap();
        let log = state.path().join("server.log");
        let mut cmd = kungfu(state.path());
        // Port 0: the OS picks a free port and kungfu logs the one it got, so
        // parallel tests can never race for the same port.
        cmd.args(["serve", "--host", "127.0.0.1", "--port", "0"])
            .arg("--skills-dir")
            .arg(skills_dir)
            .args(args)
            .envs(env.iter().copied())
            .stdout(Stdio::null())
            .stderr(fs::File::create(&log).unwrap());
        let child = cmd.spawn().expect("failed to start kungfu serve");

        let mut server = TestServer {
            child,
            base_url: String::new(),
            port: 0,
            log,
            _state: state,
        };
        server.port = server.wait_ready();
        server.base_url = format!("http://127.0.0.1:{}", server.port);
        server
    }

    /// Wait for the "Server listening" log line and return the bound port.
    fn wait_ready(&mut self) -> u16 {
        let deadline = Instant::now() + Duration::from_secs(60);
        while Instant::now() < deadline {
            if let Ok(Some(status)) = self.child.try_wait() {
                panic!("kungfu serve exited early ({status}):\n{}", self.log());
            }
            for line in self.log().lines() {
                let Ok(entry) = serde_json::from_str::<serde_json::Value>(line) else {
                    continue;
                };
                let message = entry["fields"]["message"].as_str().unwrap_or_default();
                if message.starts_with("Server listening (HTTP") {
                    let addr = entry["fields"]["address"].as_str().unwrap_or_default();
                    if let Some(port) = addr.rsplit(':').next().and_then(|p| p.parse().ok()) {
                        return port;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!(
            "kungfu serve did not start within 60s:\n{}\nthreads:\n{}",
            self.log(),
            thread_states(self.child.id())
        );
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    pub fn log(&self) -> String {
        fs::read_to_string(&self.log).unwrap_or_default()
    }
}

/// Where each thread of a stuck process is waiting (Linux), for diagnosis.
fn thread_states(pid: u32) -> String {
    let Ok(tasks) = fs::read_dir(format!("/proc/{pid}/task")) else {
        return "(unavailable)".into();
    };
    tasks
        .filter_map(|t| t.ok())
        .map(|t| {
            let p = t.path();
            let read = |f: &str| fs::read_to_string(p.join(f)).unwrap_or_default();
            format!(
                "  {} {} wchan={}",
                t.file_name().to_string_lossy(),
                read("comm").trim(),
                read("wchan").trim()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

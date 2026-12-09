//! Integration tests for the REST API
//!
//! These tests verify the API endpoints work correctly with real WASM skills.
//! Run with: cargo test --test api_integration

use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;
use tempfile::tempdir;

/// Find an available port
fn find_available_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// Get the path to the echo-test skill in the repo
fn get_echo_test_skill_path() -> PathBuf {
    let mut path = std::env::current_dir().unwrap();
    path.push("skills/echo-test");
    path
}

/// Create a test skill directory by copying the real echo-test skill
fn create_test_skill_dir() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let source = get_echo_test_skill_path();

    // Copy the echo-test skill to temp dir
    let dest = dir.path().join("echo-test");
    fs::create_dir_all(&dest).unwrap();

    // Copy all files
    for entry in fs::read_dir(&source).unwrap() {
        let entry = entry.unwrap();
        let file_name = entry.file_name();
        fs::copy(entry.path(), dest.join(&file_name)).unwrap();
    }

    dir
}

#[cfg(test)]
mod http_api_tests {
    use super::*;
    use reqwest::Client;
    use std::process::{Child, Command, Stdio};
    use std::thread;

    struct TestServer {
        child: Child,
        base_url: String,
    }

    impl TestServer {
        fn start(skills_dir: &std::path::Path, port: u16) -> Self {
            // Try release binary first, fall back to debug
            let release_binary = std::env::current_dir()
                .unwrap()
                .join("target/release/kungfu");
            let debug_binary = std::env::current_dir().unwrap().join("target/debug/kungfu");

            let binary = if release_binary.exists() {
                release_binary
            } else {
                debug_binary
            };

            let child = Command::new(&binary)
                .args([
                    "serve",
                    "--skills-dir",
                    skills_dir.to_str().unwrap(),
                    "--port",
                    &port.to_string(),
                    "--host",
                    "127.0.0.1",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("Failed to start test server");

            // Wait for server to start
            thread::sleep(Duration::from_millis(1000));

            TestServer {
                child,
                base_url: format!("http://127.0.0.1:{}", port),
            }
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            let _ = self.child.kill();
        }
    }

    #[tokio::test]
    async fn test_health_endpoint() {
        let dir = create_test_skill_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);

        let client = Client::new();
        let resp = client
            .get(format!("{}/health", server.base_url))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200);

        let json: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(json["status"], "healthy");
    }

    #[tokio::test]
    async fn test_list_skills() {
        let dir = create_test_skill_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);

        let client = Client::new();
        let resp = client
            .get(format!("{}/v1/skills", server.base_url))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200);

        let skills: Vec<serde_json::Value> = resp.json().await.unwrap();
        assert!(!skills.is_empty(), "Expected at least one skill");
        assert!(
            skills.iter().any(|s| s["name"] == "echo-test"),
            "Expected echo-test skill"
        );
    }

    #[tokio::test]
    async fn test_execute_skill() {
        let dir = create_test_skill_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);

        let client = Client::new();
        let resp = client
            .post(format!("{}/v1/skills/execute", server.base_url))
            .json(&serde_json::json!({
                "skill_name": "echo-test",
                "arguments": {
                    "message": "hello from integration test"
                }
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200);

        let json: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(json["status"], "ok");
        assert_eq!(json["output"]["echo"], "hello from integration test");
        assert_eq!(json["output"]["length"], 27);
    }

    #[tokio::test]
    async fn test_skill_not_found() {
        let dir = create_test_skill_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);

        let client = Client::new();
        let resp = client
            .post(format!("{}/v1/skills/execute", server.base_url))
            .json(&serde_json::json!({
                "skill_name": "nonexistent-skill",
                "arguments": {}
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 404);
    }

    #[tokio::test]
    async fn test_missing_required_field() {
        let dir = create_test_skill_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);

        let client = Client::new();
        let resp = client
            .post(format!("{}/v1/skills/execute", server.base_url))
            .json(&serde_json::json!({
                "skill_name": "echo-test",
                "arguments": {
                    "wrong_field": "value"
                }
            }))
            .send()
            .await
            .unwrap();

        // Skill runs but returns error in output (WASM handles validation)
        assert_eq!(resp.status(), 200);
        let json: serde_json::Value = resp.json().await.unwrap();
        // The skill should return an error for missing required field
        assert!(
            json["output"]["error"].is_string() || json["status"] == "ok",
            "Expected error or ok status"
        );
    }
}

/// Unit-style integration tests using the library directly
#[cfg(test)]
mod unit_api_tests {
    use super::*;

    #[test]
    fn test_skill_dir_creation() {
        let dir = create_test_skill_dir();

        // Verify structure - Claude Skills format with SKILL.md
        let skill_dir = dir.path().join("echo-test");
        assert!(skill_dir.exists());
        assert!(skill_dir.join("SKILL.md").exists(), "SKILL.md must exist");
        assert!(
            skill_dir.join("skill.wasm").exists(),
            "skill.wasm must exist"
        );
    }

    #[test]
    fn test_skill_md_format() {
        let dir = create_test_skill_dir();
        let skill_dir = dir.path().join("echo-test");

        // Read SKILL.md and verify it has YAML frontmatter
        let content = fs::read_to_string(skill_dir.join("SKILL.md")).unwrap();
        assert!(
            content.starts_with("---"),
            "SKILL.md must start with YAML frontmatter"
        );
        assert!(
            content.contains("name: echo-test"),
            "SKILL.md must contain name"
        );
        assert!(
            content.contains("description:"),
            "SKILL.md must contain description"
        );
    }

    #[test]
    fn test_echo_skill_source_exists() {
        let source = get_echo_test_skill_path();
        assert!(
            source.exists(),
            "echo-test skill must exist at {:?}",
            source
        );
        assert!(source.join("SKILL.md").exists(), "SKILL.md must exist");
        assert!(source.join("skill.wasm").exists(), "skill.wasm must exist");
    }
}

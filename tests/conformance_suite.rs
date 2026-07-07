//! Conformance Test Suite for KungFu Runtime API
//!
//! This test suite validates that the runtime implements the full
//! KungFu API contract as specified in docs/local-service.md.
//!
//! Run with: cargo test --test conformance_suite
//!
//! The suite covers:
//! - GET  /v1/skills           - List available skills
//! - POST /v1/skills/execute   - Execute a WASM skill
//! - POST /v1/skills/execute-script - Execute a script from a skill
//! - GET  /v1/skills/content   - Retrieve skill content (SKILL.md, resources)
//! - POST /v1/skills/validate  - Validate skill manifest
//! - GET  /health              - Health check endpoint

use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use reqwest::Client;
use serde_json::json;
use tempfile::TempDir;

/// Find an available port
fn find_available_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// Get the path to the test skills directory
fn get_test_skills_path() -> PathBuf {
    let mut path = std::env::current_dir().unwrap();
    path.push("skills");
    path
}

/// Create a temporary skills directory with test skills
fn create_test_skills_dir() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let source = get_test_skills_path();

    // Copy all test skills
    for entry in fs::read_dir(&source).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_dir() {
            let skill_name = entry.file_name();
            let dest = dir.path().join(&skill_name);
            copy_dir_recursive(&entry.path(), &dest);
        }
    }

    dir
}

/// Recursively copy a directory
fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let dest_path = dst.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir_recursive(&entry.path(), &dest_path);
        } else {
            fs::copy(entry.path(), dest_path).unwrap();
        }
    }
}

/// Test server wrapper
struct TestServer {
    child: Child,
    base_url: String,
    #[allow(dead_code)] // retained for debugging; base_url already encodes it
    port: u16,
}

impl TestServer {
    fn start(skills_dir: &std::path::Path, port: u16) -> Self {
        // Try release binary first, fall back to debug
        let release_binary = std::env::current_dir()
            .unwrap()
            .join("target/release/kungfu");
        let debug_binary = std::env::current_dir()
            .unwrap()
            .join("target/debug/kungfu");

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
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Failed to start test server");

        // Wait for server to start
        thread::sleep(Duration::from_millis(1500));

        TestServer {
            child,
            base_url: format!("http://127.0.0.1:{}", port),
            port,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

// ============================================================================
// Conformance Test Results Tracking
// ============================================================================

/// Test result for a single conformance check
#[derive(Debug)]
struct ConformanceResult {
    test_name: String,
    endpoint: String,
    passed: bool,
    message: String,
}

impl ConformanceResult {
    fn pass(test_name: &str, endpoint: &str) -> Self {
        Self {
            test_name: test_name.to_string(),
            endpoint: endpoint.to_string(),
            passed: true,
            message: "PASSED".to_string(),
        }
    }

    fn fail(test_name: &str, endpoint: &str, message: &str) -> Self {
        Self {
            test_name: test_name.to_string(),
            endpoint: endpoint.to_string(),
            passed: false,
            message: message.to_string(),
        }
    }
}

// ============================================================================
// GET /health - Health Check Endpoint
// ============================================================================

mod health_endpoint {
    use super::*;

    #[tokio::test]
    async fn test_health_returns_200() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client.get(server.url("/health")).send().await.unwrap();

        assert_eq!(resp.status(), 200, "Health endpoint should return 200");
    }

    #[tokio::test]
    async fn test_health_response_format() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client.get(server.url("/health")).send().await.unwrap();
        let json: serde_json::Value = resp.json().await.unwrap();

        assert_eq!(json["status"], "healthy", "Status should be 'healthy'");
        assert!(
            json.get("version").is_some(),
            "Response should include version"
        );
    }
}

// ============================================================================
// GET /v1/skills - List Skills Endpoint
// ============================================================================

mod list_skills_endpoint {
    use super::*;

    #[tokio::test]
    async fn test_list_skills_returns_200() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client.get(server.url("/v1/skills")).send().await.unwrap();

        assert_eq!(resp.status(), 200, "List skills should return 200");
    }

    #[tokio::test]
    async fn test_list_skills_returns_array() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client.get(server.url("/v1/skills")).send().await.unwrap();
        // Deserializing as a Vec asserts the response is a JSON array.
        let _skills: Vec<serde_json::Value> = resp.json().await.unwrap();
    }

    #[tokio::test]
    async fn test_list_skills_metadata_format() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client.get(server.url("/v1/skills")).send().await.unwrap();
        let skills: Vec<serde_json::Value> = resp.json().await.unwrap();

        // Check each skill has required metadata fields
        for skill in &skills {
            assert!(
                skill.get("name").is_some(),
                "Skill must have 'name' field"
            );
            assert!(
                skill.get("description").is_some(),
                "Skill must have 'description' field"
            );
            assert!(
                skill.get("input_schema").is_some(),
                "Skill must have 'input_schema' field"
            );
        }
    }

    #[tokio::test]
    async fn test_list_skills_finds_echo_test() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client.get(server.url("/v1/skills")).send().await.unwrap();
        let skills: Vec<serde_json::Value> = resp.json().await.unwrap();

        let echo_skill = skills.iter().find(|s| s["name"] == "echo-test");
        assert!(
            echo_skill.is_some(),
            "Should find echo-test skill in registry"
        );
    }
}

// ============================================================================
// POST /v1/skills/execute - Execute Skill Endpoint
// ============================================================================

mod execute_endpoint {
    use super::*;

    #[tokio::test]
    async fn test_execute_skill_success() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute"))
            .json(&json!({
                "skill_name": "echo-test",
                "arguments": {
                    "message": "hello conformance"
                }
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200, "Execute should return 200");

        let json: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(json["status"], "ok", "Status should be 'ok'");
        assert!(json.get("output").is_some(), "Should have output field");
    }

    #[tokio::test]
    async fn test_execute_skill_response_format() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute"))
            .json(&json!({
                "skill_name": "echo-test",
                "arguments": {
                    "message": "test message"
                }
            }))
            .send()
            .await
            .unwrap();

        let json: serde_json::Value = resp.json().await.unwrap();

        // Verify response format per docs/local-service.md
        assert!(json.get("status").is_some(), "Must have 'status' field");
        assert!(
            json.get("output").is_some() || json.get("error").is_some(),
            "Must have 'output' or 'error' field"
        );
        assert!(json.get("metadata").is_some(), "Must have 'metadata' field");

        // Check metadata fields
        let metadata = &json["metadata"];
        assert!(
            metadata.get("duration_ms").is_some(),
            "Metadata must have duration_ms"
        );
    }

    #[tokio::test]
    async fn test_execute_skill_output_correctness() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let test_message = "KungFu conformance test";

        let resp = client
            .post(server.url("/v1/skills/execute"))
            .json(&json!({
                "skill_name": "echo-test",
                "arguments": {
                    "message": test_message
                }
            }))
            .send()
            .await
            .unwrap();

        let json: serde_json::Value = resp.json().await.unwrap();

        assert_eq!(json["output"]["echo"], test_message, "Echo should match input");
        assert_eq!(
            json["output"]["length"],
            test_message.len(),
            "Length should match message length"
        );
    }

    #[tokio::test]
    async fn test_execute_skill_not_found() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute"))
            .json(&json!({
                "skill_name": "nonexistent-skill",
                "arguments": {}
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 404, "Unknown skill should return 404");
    }

    #[tokio::test]
    async fn test_execute_skill_with_session_context() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute"))
            .json(&json!({
                "skill_name": "echo-test",
                "arguments": {
                    "message": "session test"
                },
                "session": {
                    "conversation_id": "conv-123",
                    "user_id": "user-456",
                    "trace_id": "trace-789"
                }
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200, "Session context should be accepted");
    }

    #[tokio::test]
    async fn test_execute_skill_with_timeout() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute"))
            .json(&json!({
                "skill_name": "echo-test",
                "arguments": {
                    "message": "timeout test"
                },
                "timeout_ms": 5000
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200, "Custom timeout should be accepted");
    }

    #[tokio::test]
    async fn test_execute_skill_with_resource_limits() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute"))
            .json(&json!({
                "skill_name": "echo-test",
                "arguments": {
                    "message": "limits test"
                },
                "resource_limits": {
                    "max_memory_mb": 32,
                    "max_fuel": 1000000
                }
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200, "Resource limits should be accepted");
    }
}

// ============================================================================
// POST /v1/skills/execute-script - Execute Script Endpoint
// ============================================================================

mod execute_script_endpoint {
    use super::*;

    #[tokio::test]
    async fn test_execute_script_python() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute-script"))
            .json(&json!({
                "skill_name": "hello-python",
                "script": "scripts/main.py",
                "argv": [],
                "env": {},
                "stdin": "{\"name\": \"Conformance\"}"
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200, "Execute script should return 200");

        let json: serde_json::Value = resp.json().await.unwrap();
        assert!(
            json.get("status").is_some(),
            "Response must have 'status' field"
        );
        assert!(
            json.get("stdout").is_some(),
            "Response must have 'stdout' field"
        );
        assert!(
            json.get("stderr").is_some(),
            "Response must have 'stderr' field"
        );
        assert!(
            json.get("duration_ms").is_some(),
            "Response must have 'duration_ms' field"
        );
    }

    #[tokio::test]
    async fn test_execute_script_response_format() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute-script"))
            .json(&json!({
                "skill_name": "hello-python",
                "script": "scripts/main.py",
                "stdin": "{\"name\": \"Test\"}"
            }))
            .send()
            .await
            .unwrap();

        let json: serde_json::Value = resp.json().await.unwrap();

        // Parse stdout as JSON to verify correct output
        if json["status"] == "ok" {
            let stdout = json["stdout"].as_str().unwrap();
            let output: serde_json::Value = serde_json::from_str(stdout).unwrap();
            assert!(
                output.get("greeting").is_some(),
                "Script output should have greeting"
            );
        }
    }

    #[tokio::test]
    async fn test_execute_script_not_found() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute-script"))
            .json(&json!({
                "skill_name": "hello-python",
                "script": "scripts/nonexistent.py"
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 404, "Nonexistent script should return 404");
    }

    #[tokio::test]
    async fn test_execute_script_path_traversal_blocked() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute-script"))
            .json(&json!({
                "skill_name": "hello-python",
                "script": "scripts/../../../etc/passwd"
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(
            resp.status(),
            400,
            "Path traversal should return 400 validation error"
        );
    }

    #[tokio::test]
    async fn test_execute_script_must_be_in_scripts_dir() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute-script"))
            .json(&json!({
                "skill_name": "hello-python",
                "script": "SKILL.md"
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(
            resp.status(),
            400,
            "Script outside scripts/ should return 400"
        );
    }

    #[tokio::test]
    async fn test_execute_script_with_env() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/execute-script"))
            .json(&json!({
                "skill_name": "hello-python",
                "script": "scripts/main.py",
                "env": {
                    "CUSTOM_VAR": "custom_value"
                },
                "stdin": "{\"name\": \"EnvTest\"}"
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200, "Custom env vars should be accepted");
    }
}

// ============================================================================
// GET /v1/skills/content - Get Skill Content Endpoint
// ============================================================================

mod content_endpoint {
    use super::*;

    #[tokio::test]
    async fn test_get_skill_md_content() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .get(server.url("/v1/skills/content"))
            .query(&[("skill", "echo-test"), ("path", "SKILL.md")])
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200, "Get SKILL.md should return 200");

        let content = resp.text().await.unwrap();
        assert!(
            content.contains("Echo Test Skill"),
            "Content should include skill instructions"
        );
    }

    #[tokio::test]
    async fn test_get_skill_md_default_path() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .get(server.url("/v1/skills/content"))
            .query(&[("skill", "echo-test")])
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200, "Default path should be SKILL.md");
    }

    #[tokio::test]
    async fn test_get_content_skill_not_found() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .get(server.url("/v1/skills/content"))
            .query(&[("skill", "nonexistent-skill"), ("path", "SKILL.md")])
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 404, "Nonexistent skill should return 404");
    }

    #[tokio::test]
    async fn test_get_content_file_not_found() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .get(server.url("/v1/skills/content"))
            .query(&[("skill", "echo-test"), ("path", "nonexistent.md")])
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 404, "Nonexistent file should return 404");
    }
}

// ============================================================================
// POST /v1/skills/validate - Validate Skill Endpoint
// ============================================================================

mod validate_endpoint {
    use super::*;

    #[tokio::test]
    async fn test_validate_valid_skill_content() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let valid_skill_content = r#"---
name: test-skill
description: A test skill for validation
input_schema:
  type: object
  properties:
    input:
      type: string
---
# Test Skill
This is a valid skill.
"#;

        let resp = client
            .post(server.url("/v1/skills/validate"))
            .json(&json!({
                "skill_content": valid_skill_content
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), 200, "Validate should return 200");

        let json: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(json["valid"], true, "Valid skill should pass validation");
        assert!(
            json["errors"].as_array().unwrap().is_empty(),
            "Valid skill should have no errors"
        );
    }

    #[tokio::test]
    async fn test_validate_response_format() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let resp = client
            .post(server.url("/v1/skills/validate"))
            .json(&json!({
                "skill_content": "---\nname: test\ndescription: test\n---\n# Test"
            }))
            .send()
            .await
            .unwrap();

        let json: serde_json::Value = resp.json().await.unwrap();

        assert!(json.get("valid").is_some(), "Must have 'valid' field");
        assert!(json.get("errors").is_some(), "Must have 'errors' field");
        assert!(json.get("warnings").is_some(), "Must have 'warnings' field");
    }

    #[tokio::test]
    async fn test_validate_missing_frontmatter() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let invalid_content = "# No Frontmatter\nThis skill has no YAML frontmatter.";

        let resp = client
            .post(server.url("/v1/skills/validate"))
            .json(&json!({
                "skill_content": invalid_content
            }))
            .send()
            .await
            .unwrap();

        let json: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(json["valid"], false, "Invalid skill should fail validation");
        assert!(
            !json["errors"].as_array().unwrap().is_empty(),
            "Should have errors"
        );
    }

    #[tokio::test]
    async fn test_validate_missing_name() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let invalid_content = "---\ndescription: test skill without name\n---\n# Test";

        let resp = client
            .post(server.url("/v1/skills/validate"))
            .json(&json!({
                "skill_content": invalid_content
            }))
            .send()
            .await
            .unwrap();

        let json: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(json["valid"], false, "Skill without name should fail");
    }

    #[tokio::test]
    async fn test_validate_invalid_name_format() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        // Name with uppercase letters (should be lowercase only)
        let invalid_content = "---\nname: Invalid_Name\ndescription: test\n---\n# Test";

        let resp = client
            .post(server.url("/v1/skills/validate"))
            .json(&json!({
                "skill_content": invalid_content
            }))
            .send()
            .await
            .unwrap();

        let json: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(
            json["valid"], false,
            "Skill with invalid name format should fail"
        );
    }

    #[tokio::test]
    async fn test_validate_from_path() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let skill_path = dir.path().join("echo-test");

        let resp = client
            .post(server.url("/v1/skills/validate"))
            .json(&json!({
                "skill_path": skill_path.to_str().unwrap()
            }))
            .send()
            .await
            .unwrap();

        let json: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(json["valid"], true, "Valid skill from path should pass");
    }

    #[tokio::test]
    async fn test_validate_warnings_for_missing_input_schema() {
        let dir = create_test_skills_dir();
        let port = find_available_port();
        let server = TestServer::start(dir.path(), port);
        let client = Client::new();

        let content = "---\nname: test-skill\ndescription: test skill\n---\n# Test";

        let resp = client
            .post(server.url("/v1/skills/validate"))
            .json(&json!({
                "skill_content": content
            }))
            .send()
            .await
            .unwrap();

        let json: serde_json::Value = resp.json().await.unwrap();
        // This should still be valid but may have warnings
        assert!(json.get("warnings").is_some(), "Should have warnings field");
    }
}

// ============================================================================
// Comprehensive Conformance Report
// ============================================================================

#[tokio::test]
async fn test_generate_conformance_report() {
    let dir = create_test_skills_dir();
    let port = find_available_port();
    let server = TestServer::start(dir.path(), port);
    let client = Client::new();

    let mut results: Vec<ConformanceResult> = Vec::new();

    // Test health endpoint
    let resp = client.get(server.url("/health")).send().await.unwrap();
    if resp.status() == 200 {
        results.push(ConformanceResult::pass("health_check", "GET /health"));
    } else {
        results.push(ConformanceResult::fail(
            "health_check",
            "GET /health",
            &format!("Expected 200, got {}", resp.status()),
        ));
    }

    // Test list skills
    let resp = client.get(server.url("/v1/skills")).send().await.unwrap();
    if resp.status() == 200 {
        results.push(ConformanceResult::pass("list_skills", "GET /v1/skills"));
    } else {
        results.push(ConformanceResult::fail(
            "list_skills",
            "GET /v1/skills",
            &format!("Expected 200, got {}", resp.status()),
        ));
    }

    // Test execute skill
    let resp = client
        .post(server.url("/v1/skills/execute"))
        .json(&json!({
            "skill_name": "echo-test",
            "arguments": {"message": "conformance"}
        }))
        .send()
        .await
        .unwrap();
    if resp.status() == 200 {
        results.push(ConformanceResult::pass(
            "execute_skill",
            "POST /v1/skills/execute",
        ));
    } else {
        results.push(ConformanceResult::fail(
            "execute_skill",
            "POST /v1/skills/execute",
            &format!("Expected 200, got {}", resp.status()),
        ));
    }

    // Test execute-script
    let resp = client
        .post(server.url("/v1/skills/execute-script"))
        .json(&json!({
            "skill_name": "hello-python",
            "script": "scripts/main.py",
            "stdin": "{\"name\": \"Test\"}"
        }))
        .send()
        .await
        .unwrap();
    if resp.status() == 200 {
        results.push(ConformanceResult::pass(
            "execute_script",
            "POST /v1/skills/execute-script",
        ));
    } else {
        results.push(ConformanceResult::fail(
            "execute_script",
            "POST /v1/skills/execute-script",
            &format!("Expected 200, got {}", resp.status()),
        ));
    }

    // Test get content
    let resp = client
        .get(server.url("/v1/skills/content"))
        .query(&[("skill", "echo-test")])
        .send()
        .await
        .unwrap();
    if resp.status() == 200 {
        results.push(ConformanceResult::pass(
            "get_content",
            "GET /v1/skills/content",
        ));
    } else {
        results.push(ConformanceResult::fail(
            "get_content",
            "GET /v1/skills/content",
            &format!("Expected 200, got {}", resp.status()),
        ));
    }

    // Test validate
    let resp = client
        .post(server.url("/v1/skills/validate"))
        .json(&json!({
            "skill_content": "---\nname: test\ndescription: test\n---\n# Test"
        }))
        .send()
        .await
        .unwrap();
    if resp.status() == 200 {
        results.push(ConformanceResult::pass(
            "validate_skill",
            "POST /v1/skills/validate",
        ));
    } else {
        results.push(ConformanceResult::fail(
            "validate_skill",
            "POST /v1/skills/validate",
            &format!("Expected 200, got {}", resp.status()),
        ));
    }

    // Print report
    println!("\n============================================");
    println!("       CONFORMANCE TEST REPORT");
    println!("============================================");

    let passed = results.iter().filter(|r| r.passed).count();
    let total = results.len();

    for result in &results {
        let status = if result.passed { "✓" } else { "✗" };
        println!(
            "{} {} - {} ({})",
            status, result.endpoint, result.test_name, result.message
        );
    }

    println!("\n--------------------------------------------");
    println!("Results: {}/{} tests passed", passed, total);
    println!("============================================\n");

    // Assert all tests passed
    assert_eq!(
        passed, total,
        "Not all conformance tests passed: {}/{}",
        passed, total
    );
}

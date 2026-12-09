//! Integration tests for the REST API
//!
//! These tests verify the API endpoints work correctly with real WASM skills.
//! Run with: cargo test --test api_integration

mod common;

use common::{fixture_skills, TestServer};

/// A temp skills dir holding a copy of the echo-test skill
fn create_test_skill_dir() -> tempfile::TempDir {
    fixture_skills(&["echo-test"])
}

#[cfg(test)]
mod http_api_tests {
    use super::*;
    use reqwest::Client;

    #[tokio::test]
    async fn test_health_endpoint() {
        let dir = create_test_skill_dir();
        let server = TestServer::start(dir.path());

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
        let server = TestServer::start(dir.path());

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
        let server = TestServer::start(dir.path());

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
        let server = TestServer::start(dir.path());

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
        let server = TestServer::start(dir.path());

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
        // The skill must report the missing required field
        assert!(
            json["status"] == "error" || json["output"]["error"].is_string(),
            "expected an error for the missing field, got {json}"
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
        let content = std::fs::read_to_string(skill_dir.join("SKILL.md")).unwrap();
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
        let source = common::repo_path("skills/echo-test");
        assert!(
            source.exists(),
            "echo-test skill must exist at {:?}",
            source
        );
        assert!(source.join("SKILL.md").exists(), "SKILL.md must exist");
        assert!(source.join("skill.wasm").exists(), "skill.wasm must exist");
    }
}

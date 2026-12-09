//! Offline stand-in for an LLM, so the TUI works without an API key.
//!
//! It answers from the skills actually loaded: it lists them, picks the one
//! whose name or description best matches the request, and runs the example
//! skills (echo-wasm, hello-python) when asked.

use super::{ChatMessage, ChatResponse, LlmProvider, MessageRole, SkillCall, SkillCallStatus};

#[derive(Default)]
pub struct MockLlmProvider;

impl MockLlmProvider {
    pub fn new() -> Self {
        Self
    }
}

fn call(skill: &str, args: serde_json::Value) -> Option<SkillCall> {
    Some(SkillCall {
        skill_name: skill.to_string(),
        arguments: args,
        result: None,
        duration_ms: None,
        status: SkillCallStatus::Pending,
    })
}

/// (name, description) pairs from the provider's skill list
fn parse(skills: &[String]) -> Vec<(&str, &str)> {
    skills
        .iter()
        .map(|s| s.split_once('\t').unwrap_or((s.as_str(), "")))
        .collect()
}

/// The skill sharing the most words (4+ letters) with the message.
fn best_match<'a>(message: &str, skills: &[(&'a str, &'a str)]) -> Option<(&'a str, &'a str)> {
    let words: Vec<String> = message
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 4)
        .map(|w| w.trim_end_matches('s').to_string())
        .collect();
    skills
        .iter()
        .map(|(name, desc)| {
            let haystack = format!("{} {}", name, desc).to_lowercase();
            let score = words
                .iter()
                .filter(|w| haystack.contains(w.as_str()))
                .count();
            (score, (*name, *desc))
        })
        .filter(|(score, _)| *score > 0)
        .max_by_key(|(score, _)| *score)
        .map(|(_, skill)| skill)
}

#[async_trait::async_trait]
impl LlmProvider for MockLlmProvider {
    async fn generate(&self, messages: &[ChatMessage], skills: &[String]) -> ChatResponse {
        let message = messages
            .iter()
            .rev()
            .find(|m| m.role == MessageRole::User)
            .map(|m| m.content.as_str())
            .unwrap_or("");
        let lower = message.to_lowercase();
        let skills = parse(skills);
        let has = |name: &str| skills.iter().any(|(n, _)| *n == name);

        if skills.is_empty() {
            return ChatResponse {
                content: "No skills are loaded. Point --skills-dir at a folder of skills, \
                          or run `kungfu serve` once to create ./skills with examples."
                    .into(),
                skill_call: None,
            };
        }

        if [
            "list",
            "available",
            "which skills",
            "what skills",
            "what can",
        ]
        .iter()
        .any(|t| lower.contains(t))
            && best_match(message, &skills).is_none_or(|_| lower.contains("skills"))
        {
            let mut content = format!("{} skills are loaded:\n\n", skills.len());
            for (name, desc) in &skills {
                content.push_str(&format!("- {}: {}\n", name, desc));
            }
            return ChatResponse {
                content,
                skill_call: None,
            };
        }

        if lower.starts_with("echo") && has("echo-wasm") {
            let text = message[4..].trim();
            return ChatResponse {
                content: "Running echo-wasm in the WebAssembly sandbox.".into(),
                skill_call: call(
                    "echo-wasm",
                    serde_json::json!({ "message": if text.is_empty() { "hello" } else { text } }),
                ),
            };
        }

        if (lower.contains("greet") || lower.starts_with("hello") || lower.starts_with("hi "))
            && has("hello-python")
        {
            return ChatResponse {
                content: "Running hello-python.".into(),
                skill_call: call("hello-python", serde_json::json!({ "name": "there" })),
            };
        }

        if let Some((name, desc)) = best_match(message, &skills) {
            return ChatResponse {
                content: format!(
                    "{} fits this: {}\n\nIn a real session the model would now load its \
                     instructions. (Mock mode: no LLM is connected.)",
                    name, desc
                ),
                skill_call: None,
            };
        }

        ChatResponse {
            content: "Mock mode (no LLM connected). Try:\n\
                      - 'Which skills are available?'\n\
                      - 'Echo hello world' (runs echo-wasm in the sandbox)\n\
                      - a task, e.g. 'write release notes for this diff'\n\n\
                      Press 2 for the Skills tab. Set OPENAI_API_KEY (or --api-base-url) \
                      for real answers."
                .into(),
            skill_call: None,
        }
    }

    fn is_mock(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(text: &str) -> ChatResponse {
        let skills = vec![
            "summarize-changes\tTurn a diff or a list of commits into release notes".to_string(),
            "echo-wasm\tEcho a message back with its length".to_string(),
        ];
        let messages = vec![ChatMessage {
            role: MessageRole::User,
            content: text.into(),
            skill_call: None,
        }];
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(MockLlmProvider::new().generate(&messages, &skills))
    }

    #[test]
    fn answers_from_loaded_skills() {
        assert!(ask("which skills are available?")
            .content
            .contains("summarize-changes"));
        assert!(ask("write release notes for this diff")
            .content
            .contains("summarize-changes fits"));
        let echo = ask("echo hi there");
        assert_eq!(echo.skill_call.unwrap().arguments["message"], "hi there");
        assert!(!ask("anything").content.contains("weather"));
    }
}

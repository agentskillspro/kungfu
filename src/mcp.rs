//! `kungfu mcp`: kungfu as a Model Context Protocol server over stdio.
//!
//! Agents (Claude Code, Codex, Cursor, ...) get kungfu's scanner and runtime
//! as tools: vet a skill before adopting it, list and read skills, run one in
//! the sandbox, and author new ones. Messages are newline-delimited JSON-RPC
//! 2.0 on stdin/stdout; logs go to stderr, so nothing else may write to
//! stdout while serving.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::config::{Config, ScanEnforce};
use crate::error::{Error, Result};
use crate::scan::{self, IssueSeverity, SecurityStatus};
use crate::skill::{LoadedSkill, RuntimeType};

/// Newest protocol revision first; we answer with the client's if we know it.
const PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "kungfu checks and runs Agent Skills (folders with a SKILL.md).
- Before adopting, installing or running a skill you did not write, call scan_skill on its folder. status \"Critical\" means do not use it; read the issues. \"Warning\" means review the listed lines first.
- list_skills shows what is available; read_skill returns a skill's SKILL.md or another file in it.
- run_skill executes a skill: WebAssembly skills run sandboxed (CPU, memory and time limits, no file system, network only if declared); Python/Bash script skills run as host processes with a scrubbed environment and a time limit, so only run scripts that scanned clean. Instructions-only skills return their instructions.
- create_skill writes a new skill folder and returns its scan and validation; use validate_skill after editing one.
Paths may be absolute or relative to the server's working directory; a bare name refers to a skill in the skills directory.";

pub struct McpServer {
    skills_dir: PathBuf,
    config: Config,
}

impl McpServer {
    pub fn new(skills_dir: PathBuf, config: Config) -> Self {
        Self { skills_dir, config }
    }

    /// Serve until stdin closes.
    pub async fn serve(&self) -> Result<()> {
        let mut lines = BufReader::new(tokio::io::stdin()).lines();
        let mut stdout = tokio::io::stdout();
        while let Some(line) = lines.next_line().await? {
            if line.trim().is_empty() {
                continue;
            }
            let reply = match serde_json::from_str::<Value>(&line) {
                Ok(Value::Array(batch)) => {
                    let mut replies = Vec::new();
                    for msg in batch {
                        if let Some(r) = self.handle(msg).await {
                            replies.push(r);
                        }
                    }
                    (!replies.is_empty()).then_some(Value::Array(replies))
                }
                Ok(msg) => self.handle(msg).await,
                Err(e) => Some(error_response(
                    Value::Null,
                    -32700,
                    &format!("Parse error: {}", e),
                )),
            };
            if let Some(reply) = reply {
                let mut bytes = serde_json::to_vec(&reply)?;
                bytes.push(b'\n');
                stdout.write_all(&bytes).await?;
                stdout.flush().await?;
            }
        }
        Ok(())
    }

    /// Handle one JSON-RPC message; notifications get no reply.
    pub async fn handle(&self, msg: Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(json!({}));

        let Some(id) = id else {
            // notifications/initialized, notifications/cancelled, ...
            return None;
        };

        let result = match method {
            "initialize" => Ok(self.initialize(&params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tool_definitions() })),
            "tools/call" => Ok(self.call_tool(&params).await),
            "resources/list" => Ok(json!({ "resources": [] })),
            "prompts/list" => Ok(json!({ "prompts": [] })),
            _ => Err((-32601, format!("Method not found: {}", method))),
        };
        Some(match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, message)) => error_response(id, code, &message),
        })
    }

    fn initialize(&self, params: &Value) -> Value {
        let requested = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or(PROTOCOL_VERSIONS[0]);
        let version = PROTOCOL_VERSIONS
            .iter()
            .find(|v| **v == requested)
            .copied()
            .unwrap_or(PROTOCOL_VERSIONS[0]);
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": {
                "name": "kungfu",
                "title": "kungfu: Agent Skills scanner and sandbox",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "instructions": INSTRUCTIONS,
        })
    }

    async fn call_tool(&self, params: &Value) -> Value {
        let name = params.get("name").and_then(Value::as_str).unwrap_or("");
        let args = params.get("arguments").cloned().unwrap_or(json!({}));
        let outcome = match name {
            "scan_skill" => self.scan_skill(&args),
            "validate_skill" => self.validate_skill(&args),
            "list_skills" => self.list_skills(&args),
            "read_skill" => self.read_skill(&args),
            "run_skill" => self.run_skill(&args).await,
            "create_skill" => self.create_skill(&args),
            other => Err(Error::Validation(format!(
                "unknown tool '{}'; call tools/list for the available tools",
                other
            ))),
        };
        match outcome {
            Ok((summary, structured)) => json!({
                "content": [{
                    "type": "text",
                    "text": format!("{}\n\n{}", summary, serde_json::to_string_pretty(&structured).unwrap_or_default()),
                }],
                "structuredContent": structured,
                "isError": false,
            }),
            Err(e) => json!({
                "content": [{ "type": "text", "text": e.to_string() }],
                "isError": true,
            }),
        }
    }

    /// A skill argument: an existing directory path, or a name in the skills
    /// directory.
    fn resolve_skill(&self, args: &Value, key: &str) -> Result<PathBuf> {
        let value = args
            .get(key)
            .and_then(Value::as_str)
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(|| Error::Validation(format!("'{}' is required", key)))?;
        let as_path = Path::new(value);
        if as_path.is_dir() {
            return Ok(as_path.to_path_buf());
        }
        let in_dir = crate::fsutil::safe_join(&self.skills_dir, value)?;
        if in_dir.is_dir() {
            return Ok(in_dir);
        }
        Err(Error::SkillNotFound(format!(
            "'{}' is neither a directory nor a skill in {} (call list_skills)",
            value,
            self.skills_dir.display()
        )))
    }

    fn scan_skill(&self, args: &Value) -> Result<(String, Value)> {
        let dir = self.resolve_skill(args, "path")?;
        let result = scan::scan_skill(&dir)?;
        let report = scan_report(&result);
        let summary = match result.overall_status {
            SecurityStatus::Critical => format!(
                "{}: CRITICAL. Do not adopt or run this skill. {}",
                result.skill_name, result.summary
            ),
            SecurityStatus::Warning => format!(
                "{}: WARNING. Review the listed lines before using it. {}",
                result.skill_name, result.summary
            ),
            _ => format!("{}: no findings. {}", result.skill_name, result.summary),
        };
        Ok((summary, report))
    }

    fn validate_skill(&self, args: &Value) -> Result<(String, Value)> {
        let dir = self.resolve_skill(args, "path")?;
        let (errors, warnings) = validate_dir(&dir);
        let valid = errors.is_empty();
        Ok((
            format!(
                "{}: {} ({} errors, {} warnings)",
                dir.display(),
                if valid { "valid" } else { "invalid" },
                errors.len(),
                warnings.len()
            ),
            json!({ "path": dir, "valid": valid, "errors": errors, "warnings": warnings }),
        ))
    }

    fn list_skills(&self, args: &Value) -> Result<(String, Value)> {
        let dir = args
            .get("skills_dir")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .unwrap_or_else(|| self.skills_dir.clone());
        let (skills, problems) = local_skills(&dir)?;
        Ok((
            format!("{} skills in {}", skills.len(), dir.display()),
            json!({ "skills_dir": dir, "skills": skills, "unloadable": problems }),
        ))
    }

    fn read_skill(&self, args: &Value) -> Result<(String, Value)> {
        let dir = self.resolve_skill(args, "skill")?;
        let file = args
            .get("file")
            .and_then(Value::as_str)
            .unwrap_or("SKILL.md");
        let path = crate::fsutil::safe_join(&dir, file)?;
        let bytes = std::fs::read(&path)
            .map_err(|e| Error::SkillNotFound(format!("{}: {}", path.display(), e)))?;
        const MAX: usize = 256 * 1024;
        let truncated = bytes.len() > MAX;
        let text = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX)]).into_owned();
        let files: Vec<String> = crate::management::list_skill_files(&dir)
            .map(|fs| fs.into_iter().map(|f| f.path).collect())
            .unwrap_or_default();
        Ok((
            format!(
                "{} ({} bytes{})",
                path.display(),
                bytes.len(),
                if truncated { ", truncated" } else { "" }
            ),
            json!({ "path": path, "content": text, "truncated": truncated, "files": files }),
        ))
    }

    async fn run_skill(&self, args: &Value) -> Result<(String, Value)> {
        let dir = self.resolve_skill(args, "skill")?;
        let input = args.get("input").cloned().unwrap_or(json!({}));
        let skill = LoadedSkill::from_dir(&dir)?;

        // Same rule as the server and CLI: under enforce = block, a Critical
        // scan refuses to run.
        if self.config.scan.enforce == ScanEnforce::Block {
            let result = scan::scan_skill(&dir)?;
            if result.overall_status == SecurityStatus::Critical {
                return Err(Error::Blocked(format!(
                    "{}: {} Scan enforcement is \"block\".",
                    skill.manifest.name, result.summary
                )));
            }
        }

        let limits = crate::config::ResourceLimits::from_config(&self.config.runtime);
        let result = match skill.runtime_type {
            RuntimeType::Wasm => {
                crate::runtime::WasmRuntime::new(&self.config.runtime)?
                    .execute(&skill, input, limits)
                    .await?
            }
            RuntimeType::Script => {
                crate::script::execute_script(&skill, &input, self.config.runtime.timeout_ms)
                    .await?
            }
            RuntimeType::None => {
                return Ok((
                    format!(
                        "{} has instructions only; follow them yourself.",
                        skill.manifest.name
                    ),
                    json!({
                        "skill": skill.manifest.name,
                        "runtime": "instructions",
                        "instructions": skill.instructions,
                    }),
                ));
            }
        };
        let ok = result.status == "ok";
        let structured = json!({
            "skill": skill.manifest.name,
            "runtime": runtime_name(&skill.runtime_type),
            "status": result.status,
            "output": result.output,
            "error": result.error,
            "logs": result.metadata.logs,
            "duration_ms": result.metadata.duration_ms,
        });
        if ok {
            Ok((
                format!("{} ran successfully", skill.manifest.name),
                structured,
            ))
        } else {
            Err(Error::SkillExecution(format!(
                "{} failed: {}\n\n{}",
                skill.manifest.name,
                result.error.unwrap_or_default(),
                serde_json::to_string_pretty(&structured).unwrap_or_default()
            )))
        }
    }

    fn create_skill(&self, args: &Value) -> Result<(String, Value)> {
        let get = |k: &str| {
            args.get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let name = get("name");
        let description = get("description");
        let instructions = get("instructions");
        crate::management::validate_skill_name(&name)?;
        if description.is_empty() {
            return Err(Error::Validation(
                "'description' is required: say what the skill does and when to use it".into(),
            ));
        }
        let parent = args
            .get("dir")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .unwrap_or_else(|| self.skills_dir.clone());
        let dir = parent.join(&name);
        if dir.exists() {
            return Err(Error::SkillExists(format!(
                "{} already exists",
                dir.display()
            )));
        }
        std::fs::create_dir_all(&dir)?;
        let body = if instructions.is_empty() {
            format!(
                "# {}\n\nDescribe the steps the agent should follow.\n",
                name
            )
        } else {
            instructions
        };
        let content = crate::management::generate_skill_md(
            &name,
            &description,
            args.get("version").and_then(Value::as_str),
            None,
            None,
            &body,
        );
        std::fs::write(dir.join("SKILL.md"), content)?;

        let (errors, warnings) = validate_dir(&dir);
        let scan = scan::scan_skill(&dir)?;
        Ok((
            format!("Created {}", dir.display()),
            json!({
                "path": dir,
                "valid": errors.is_empty(),
                "errors": errors,
                "warnings": warnings,
                "scan": scan_report(&scan),
            }),
        ))
    }
}

/// Skills in a directory (one level deep), plus any that failed to load.
pub fn local_skills(dir: &Path) -> Result<(Vec<Value>, Vec<Value>)> {
    let mut skills = Vec::new();
    let mut problems = Vec::new();
    if dir.is_dir() {
        let mut entries: Vec<_> = std::fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            if !path.join("SKILL.md").is_file() {
                continue;
            }
            match LoadedSkill::from_dir(&path) {
                Ok(skill) => skills.push(json!({
                    "name": skill.manifest.name,
                    "description": skill.manifest.description,
                    "version": skill.manifest.declared_version(),
                    "runtime": runtime_name(&skill.runtime_type),
                    "path": path,
                })),
                Err(e) => problems.push(json!({ "path": path, "error": e.to_string() })),
            }
        }
    }
    Ok((skills, problems))
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn runtime_name(rt: &RuntimeType) -> &'static str {
    match rt {
        RuntimeType::Wasm => "wasm",
        RuntimeType::Script => "script",
        RuntimeType::None => "instructions",
    }
}

/// Structured, stable view of a scan (also used by `kungfu scan --format json`).
pub fn scan_report(result: &scan::ScanResult) -> Value {
    let count = |s: IssueSeverity| result.issues.iter().filter(|i| i.severity == s).count();
    json!({
        "skill": result.skill_name,
        "path": result.skill_path,
        "status": format!("{:?}", result.overall_status),
        "safe_to_use": result.overall_status != SecurityStatus::Critical,
        "counts": {
            "critical": count(IssueSeverity::Critical),
            "warning": count(IssueSeverity::Warning),
        },
        "issues": result.issues.iter().map(|i| json!({
            "severity": format!("{:?}", i.severity),
            "category": format!("{:?}", i.category),
            "message": i.message,
            "file": i.file,
            "line": i.line,
            "rule": i.rule,
            "snippet": i.snippet,
            "recommendation": i.recommendation,
        })).collect::<Vec<_>>(),
        "urls": result.urls_found.iter().map(|u| json!({
            "url": u.url,
            "file": u.file,
            "line": u.line,
            "reputation": u.reputation.to_string(),
        })).collect::<Vec<_>>(),
        "summary": result.summary,
        "scanner": { "name": "kungfu", "version": env!("CARGO_PKG_VERSION") },
    })
}

/// Validate a skill directory without printing (errors, warnings).
pub fn validate_dir(dir: &Path) -> (Vec<String>, Vec<String>) {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    match std::fs::read_to_string(dir.join("SKILL.md")) {
        Ok(content) if content.starts_with("---") => {
            crate::validate_agent_skill(dir, &content, &mut errors, &mut warnings, &mut |_| {});
            if let Err(e) = LoadedSkill::from_dir(dir) {
                errors.push(format!("kungfu cannot load this skill: {}", e));
            }
        }
        Ok(_) => errors.push("SKILL.md has no YAML frontmatter (it must start with ---)".into()),
        Err(e) => errors.push(format!("cannot read SKILL.md: {}", e)),
    }
    (errors, warnings)
}

fn tool_definitions() -> Value {
    let path = json!({
        "type": "string",
        "description": "Skill folder (absolute, or relative to the server's working directory), or the name of a skill in the skills directory"
    });
    json!([
        {
            "name": "scan_skill",
            "title": "Security-scan a skill",
            "description": "Scan every file of a skill for prompt injection, credential exfiltration, shell execution, curl|sh, hidden Unicode and obfuscation. Call this before adopting, installing or running a skill you did not write. status Critical = do not use.",
            "inputSchema": { "type": "object", "properties": { "path": path }, "required": ["path"] },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "validate_skill",
            "title": "Validate a skill's structure",
            "description": "Check a skill's SKILL.md frontmatter and layout against the Agent Skills format. Returns errors (must fix) and warnings.",
            "inputSchema": { "type": "object", "properties": { "path": path }, "required": ["path"] },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "list_skills",
            "title": "List skills",
            "description": "List the skills in the skills directory (or another directory): name, description, version, runtime (wasm, script or instructions) and path.",
            "inputSchema": { "type": "object", "properties": {
                "skills_dir": { "type": "string", "description": "Directory to list instead of the server's skills directory" }
            } },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "read_skill",
            "title": "Read a skill's files",
            "description": "Return a skill's SKILL.md (or another file in it) and the list of its files.",
            "inputSchema": { "type": "object", "properties": {
                "skill": path,
                "file": { "type": "string", "description": "File inside the skill, e.g. scripts/main.py (default SKILL.md)" }
            }, "required": ["skill"] },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "run_skill",
            "title": "Run a skill",
            "description": "Execute a skill with a JSON input. WebAssembly skills run sandboxed; Python/Bash scripts run as host processes with a scrubbed environment and a time limit (scan them first). Instructions-only skills return their instructions.",
            "inputSchema": { "type": "object", "properties": {
                "skill": path,
                "input": { "type": "object", "description": "JSON input passed to the skill" }
            }, "required": ["skill"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": true }
        },
        {
            "name": "create_skill",
            "title": "Create a skill",
            "description": "Write a new skill folder with a SKILL.md, then return its validation and scan results.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string", "description": "lowercase letters, digits and hyphens, e.g. release-notes" },
                "description": { "type": "string", "description": "What the skill does and when an agent should use it" },
                "instructions": { "type": "string", "description": "Markdown body of SKILL.md" },
                "version": { "type": "string" },
                "dir": { "type": "string", "description": "Parent directory (default: the skills directory)" }
            }, "required": ["name", "description"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false }
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(dir: &Path) -> McpServer {
        McpServer::new(dir.to_path_buf(), Config::default())
    }

    async fn call(s: &McpServer, tool: &str, args: Value) -> Value {
        s.handle(json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": tool, "arguments": args }
        }))
        .await
        .unwrap()["result"]
            .clone()
    }

    #[tokio::test]
    async fn handshake_and_tool_list() {
        let dir = tempfile::tempdir().unwrap();
        let s = server(dir.path());
        let init = s
            .handle(json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}))
            .await
            .unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert!(init["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("scan_skill"));
        assert!(s
            .handle(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .await
            .is_none());
        let tools = s
            .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}))
            .await
            .unwrap();
        let names: Vec<_> = tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            names,
            [
                "scan_skill",
                "validate_skill",
                "list_skills",
                "read_skill",
                "run_skill",
                "create_skill"
            ]
        );
        let unknown = s
            .handle(json!({"jsonrpc":"2.0","id":3,"method":"nope"}))
            .await
            .unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn tools_work_on_the_starter_skills() {
        let dir = tempfile::tempdir().unwrap();
        crate::starter::seed(dir.path()).unwrap();
        let s = server(dir.path());

        let list = call(&s, "list_skills", json!({})).await;
        assert_eq!(
            list["structuredContent"]["skills"]
                .as_array()
                .unwrap()
                .len(),
            3
        );

        let scan = call(&s, "scan_skill", json!({ "path": "hello-python" })).await;
        assert_eq!(scan["structuredContent"]["status"], "Clean");
        assert_eq!(scan["structuredContent"]["safe_to_use"], true);

        let run = call(
            &s,
            "run_skill",
            json!({ "skill": "echo-wasm", "input": { "message": "hi" } }),
        )
        .await;
        assert_eq!(run["isError"], false, "{run}");
        assert_eq!(run["structuredContent"]["output"]["echoed"], "hi");

        let read = call(
            &s,
            "read_skill",
            json!({ "skill": "hello-python", "file": "scripts/main.py" }),
        )
        .await;
        assert!(read["structuredContent"]["content"]
            .as_str()
            .unwrap()
            .contains("Hello"));

        let escape = call(
            &s,
            "read_skill",
            json!({ "skill": "hello-python", "file": "../../etc/passwd" }),
        )
        .await;
        assert_eq!(escape["isError"], true);

        let created = call(
            &s,
            "create_skill",
            json!({
                "name": "release-notes",
                "description": "Turn a diff into release notes. Use when asked for a changelog.",
                "instructions": "# Release notes\n\nGroup changes into New, Improved, Fixed."
            }),
        )
        .await;
        assert_eq!(created["structuredContent"]["valid"], true, "{created}");
        assert_eq!(created["structuredContent"]["scan"]["status"], "Clean");
        let validated = call(&s, "validate_skill", json!({ "path": "release-notes" })).await;
        assert_eq!(validated["structuredContent"]["valid"], true);
    }

    #[tokio::test]
    async fn critical_scan_is_reported_as_unsafe() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scan");
        let s = server(&root);
        let scan = call(&s, "scan_skill", json!({ "path": "prompt-injection" })).await;
        assert_eq!(scan["structuredContent"]["safe_to_use"], false);
        assert!(scan["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Do not adopt"));
    }
}

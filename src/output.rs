//! Machine-readable output for agents and scripts.
//!
//! With `--json` (or `KUNGFU_JSON=1`) every command prints exactly one JSON
//! object on stdout: the result with `"ok": true`, or
//! `{"ok": false, "error": {"code", "message", "hint"}}`. Logs stay on
//! stderr. Exit codes are the same with or without `--json`:
//!
//! | code | meaning |
//! |---|---|
//! | 0 | success |
//! | 1 | the operation failed |
//! | 2 | invalid command line (usage) |
//! | 3 | blocked: a security finding at or above `--fail-on`, or scan enforcement/policy refused |
//! | 4 | not found: no such skill, path or registry entry |

use std::sync::OnceLock;

use serde_json::{json, Value};

use crate::error::Error;

/// Bumped when a field is removed or changes meaning (additions don't bump).
pub const SCHEMA_VERSION: u32 = 1;

pub const EXIT_FAILED: i32 = 1;
pub const EXIT_BLOCKED: i32 = 3;
pub const EXIT_NOT_FOUND: i32 = 4;

static JSON: OnceLock<bool> = OnceLock::new();

pub fn set_json(enabled: bool) {
    let _ = JSON.set(enabled);
}

/// Whether results should be printed as JSON.
pub fn json() -> bool {
    *JSON.get().unwrap_or(&false)
}

/// Print a successful result object (adds `ok` and `schema_version`).
pub fn emit(mut value: Value) {
    if let Value::Object(map) = &mut value {
        map.insert("ok".into(), json!(true));
        map.insert("schema_version".into(), json!(SCHEMA_VERSION));
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&value).unwrap_or_default()
    );
}

/// Stable error code, exit code and a hint on how to fix it.
pub fn classify(error: &Error) -> (&'static str, i32, Option<String>) {
    match error {
        Error::SkillNotFound(_) => (
            "not_found",
            EXIT_NOT_FOUND,
            Some("check the name or path; `kungfu list --json` shows local and installed skills".into()),
        ),
        Error::RegistryNotFound(_) => (
            "registry_not_found",
            EXIT_NOT_FOUND,
            Some("`kungfu registry list` shows configured registries; run `kungfu update` after adding one".into()),
        ),
        Error::Blocked(_) => (
            "blocked",
            EXIT_BLOCKED,
            Some("fix the findings shown by `kungfu scan <dir> --json`, or change [scan] enforce".into()),
        ),
        Error::Validation(_) | Error::InvalidManifest(_) | Error::InvalidPath(_) => {
            ("invalid", EXIT_FAILED, None)
        }
        Error::Config(_) => ("config", EXIT_FAILED, None),
        Error::SkillExecution(_) | Error::WasmRuntime(_) | Error::Timeout(_) | Error::ResourceLimit(_) => {
            ("execution_failed", EXIT_FAILED, None)
        }
        Error::Http(_) | Error::GitHubApi(_) => ("network", EXIT_FAILED, None),
        Error::Json(_) => (
            "invalid_json",
            EXIT_FAILED,
            Some("--input must be a JSON object, e.g. --input '{\"name\":\"Ada\"}'".into()),
        ),
        _ => ("error", EXIT_FAILED, None),
    }
}

/// Report a failed command; returns the exit code to use.
pub fn report_error(error: &Error) -> i32 {
    let (code, exit, hint) = classify(error);
    if json() {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ok": false,
                "schema_version": SCHEMA_VERSION,
                "error": { "code": code, "message": error.to_string(), "hint": hint },
            }))
            .unwrap_or_default()
        );
    } else {
        eprintln!("error: {}", error);
        if let Some(hint) = hint {
            eprintln!("hint: {}", hint);
        }
    }
    exit
}

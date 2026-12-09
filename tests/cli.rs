//! The CLI as a user drives it: help, the authoring loop, scanning, and
//! config handling.

mod common;

use common::{kungfu, repo_path};

fn ok(cmd: &mut std::process::Command) -> String {
    let out = cmd.output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{:?} failed:\n{text}", cmd);
    text
}

#[test]
fn every_subcommand_has_help() {
    let state = tempfile::tempdir().unwrap();
    for sub in [
        "serve",
        "run",
        "validate",
        "scan",
        "info",
        "doctor",
        "update",
        "search",
        "install",
        "uninstall",
        "deps",
        "upgrade",
        "pin",
        "unpin",
        "list",
        "new",
        "build",
        "package",
        "test",
        "publish",
        "show",
        "audit",
        "bench",
        "repl",
        "tui",
        "registry",
        "auth",
    ] {
        ok(kungfu(state.path()).args([sub, "--help"]));
    }
}

#[test]
fn authoring_loop_new_validate_scan_test_package() {
    let state = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();

    ok(kungfu(state.path())
        .current_dir(work.path())
        .args(["new", "release-notes"]));
    let skill = work.path().join("release-notes");
    assert!(skill.join("SKILL.md").is_file());

    ok(kungfu(state.path()).arg("validate").arg(&skill));

    let out = kungfu(state.path())
        .args(["scan", "--format", "json"])
        .arg(&skill)
        .output()
        .unwrap();
    assert!(out.status.success());
    let report: serde_json::Value = serde_json::from_slice(&out.stdout)
        .expect("scan --format json must print only JSON on stdout");
    assert_eq!(report["status"], "CLEAN");

    let text = ok(kungfu(state.path()).arg("test").arg(&skill));
    assert!(text.contains("Exit code: 0"), "{text}");

    ok(kungfu(state.path())
        .current_dir(work.path())
        .arg("package")
        .arg(&skill));
    assert!(work.path().join("release-notes-0.1.0.zip").is_file());
}

#[test]
fn scan_exits_nonzero_on_critical_findings() {
    let state = tempfile::tempdir().unwrap();
    let out = kungfu(state.path())
        .arg("scan")
        .arg(repo_path("tests/fixtures/scan/prompt-injection"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("CRITICAL"), "{text}");
    assert!(text.contains("PROMPT_INJECTION"), "{text}");
}

#[test]
fn test_runs_script_skill_with_input() {
    let state = tempfile::tempdir().unwrap();
    let text = ok(kungfu(state.path())
        .arg("test")
        .arg(repo_path("starter/hello-python"))
        .args(["--input", r#"{"name":"Ada"}"#]));
    assert!(text.contains("Hello, Ada!"), "{text}");
}

#[test]
fn invalid_config_file_is_a_clear_error() {
    let state = tempfile::tempdir().unwrap();
    let cfg = state.path().join("kungfu.toml");
    std::fs::write(&cfg, "[server\nport = 1").unwrap();
    let out = kungfu(state.path())
        .arg("--config")
        .arg(&cfg)
        .arg("info")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("invalid config"), "{text}");
}

#[test]
fn bad_scan_enforce_value_is_rejected() {
    let state = tempfile::tempdir().unwrap();
    let out = kungfu(state.path())
        .env("KUNGFU_SCAN_ENFORCE", "sometimes")
        .arg("info")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("off, warn or block"));
}

#[test]
fn registry_add_and_remove_edit_the_config_file() {
    let state = tempfile::tempdir().unwrap();
    let cfg = state.path().join("kungfu.toml");
    std::fs::write(&cfg, "# mine\n[scan]\nenforce = \"block\"\n").unwrap();

    ok(kungfu(state.path()).arg("--config").arg(&cfg).args([
        "registry",
        "add",
        "--name",
        "internal",
        "--url",
        "https://skills.example.internal",
    ]));
    let text = std::fs::read_to_string(&cfg).unwrap();
    assert!(text.contains("https://skills.example.internal"), "{text}");
    assert!(
        text.contains("enforce = \"block\""),
        "kept other settings: {text}"
    );

    let list = ok(kungfu(state.path())
        .arg("--config")
        .arg(&cfg)
        .args(["registry", "list"]));
    assert!(list.contains("internal"), "{list}");

    ok(kungfu(state.path())
        .arg("--config")
        .arg(&cfg)
        .args(["registry", "remove", "internal"]));
    assert!(!std::fs::read_to_string(&cfg).unwrap().contains("internal"));
}

#[cfg(unix)]
#[test]
fn auth_api_key_is_stored_with_private_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let state = tempfile::tempdir().unwrap();
    let cfg = state.path().join("kungfu.toml");
    ok(kungfu(state.path())
        .arg("--config")
        .arg(&cfg)
        .args(["auth", "api-key", "internal", "--key", "k-123"]));
    let mode = std::fs::metadata(&cfg).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let status = ok(kungfu(state.path())
        .arg("--config")
        .arg(&cfg)
        .args(["auth", "status"]));
    assert!(status.contains("internal: configured"), "{status}");
    assert!(!status.contains("k-123"), "secret printed: {status}");
}

#[test]
fn test_and_run_use_the_hardened_runner() {
    let state = tempfile::tempdir().unwrap();
    let skill = state.path().join("s");
    std::fs::create_dir_all(skill.join("scripts")).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: s\ndescription: d\n---\n",
    )
    .unwrap();
    std::fs::write(
        skill.join("scripts/run.sh"),
        "echo \"secret=${HOST_SECRET:-none}\"\nexit 3\n",
    )
    .unwrap();

    // `test`: the host environment is not passed through, and a failing
    // script fails the command
    let out = kungfu(state.path())
        .env("HOST_SECRET", "leak")
        .arg("test")
        .arg(&skill)
        .args(["--input", "{}"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!out.status.success());
    assert!(stdout.contains("secret=none"), "{stdout}");

    // `run` executes script skills too, and reports the failure
    let out = kungfu(state.path())
        .arg("run")
        .arg(&skill)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("exited with code 3"));
}

#[test]
fn block_enforcement_applies_to_cli_run() {
    let state = tempfile::tempdir().unwrap();
    let out = kungfu(state.path())
        .env("KUNGFU_SCAN_ENFORCE", "block")
        .arg("run")
        .arg(repo_path("tests/fixtures/scan/prompt-injection"))
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Blocked by security scan"));
}

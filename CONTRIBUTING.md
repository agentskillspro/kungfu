# Contributing to kungfu

Thanks for helping. kungfu scans, sandboxes and serves Agent Skills, so
correctness and safety matter more than features. Small, well-tested changes
are the easiest to accept.

## Finding something to work on

Open work is on the [AgentSkillsPro roadmap board](https://github.com/orgs/agentskillspro/projects/1).
Issues labelled `good first issue` are small and self-contained, `help wanted`
marks work maintainers would welcome, and `agent-ready` issues name the files
involved and say when the work is done. Comment on an issue before you start so
nobody duplicates it. For a new feature, open an issue first and describe the
problem.

New to the project? See the [call for contributors](https://github.com/agentskillspro/.github/discussions/3)
and the [Open Source Mentorship Programme](https://github.com/agentskillspro/.github/discussions/2).
Every PR gets a maintainer review, and contributors are credited in the release
notes.

## Security problems

Do not open a public issue, pull request or discussion for a vulnerability:
a scanner bypass, a sandbox escape, an auth bypass, path traversal and the like.
Use the repository's Security tab, "Report a vulnerability", which reaches the
maintainers privately. Script skills (Python, Bash) are host processes and are
not sandboxed by design; the README explains this.

## Releasing

1. Add the release's changes to `CHANGELOG.md` under `## [X.Y.Z] - YYYY-MM-DD`
   (move them out of `[Unreleased]`) and set `version` in `Cargo.toml`.
2. Tag the commit `vX.Y.Z` and push the tag: `git tag vX.Y.Z && git push origin vX.Y.Z`.
3. The release workflow builds the binaries, creates the GitHub release with that
   changelog section as its notes, then publishes. It stops before publishing if
   the section is missing.

## Development setup

You need Rust 1.97 or newer (`rust-version` in `Cargo.toml`). Node is only
needed for the web UI.

```bash
git clone https://github.com/agentskillspro/kungfu
cd kungfu
cargo test --all-features       # unit, API, conformance, security, registry and CLI tests
cargo run -- serve              # http://127.0.0.1:8400/ui
```

A fresh clone builds without the web UI; `/ui` then shows a placeholder. To
build the UI into the binary:

```bash
npm ci --prefix web-ui && npm run build --prefix web-ui
```

## Before opening a pull request

Run what CI runs for the part you changed:

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
npm test --prefix web-ui && npm run build --prefix web-ui   # if you changed web-ui/
shellcheck install.sh                                        # if you changed install.sh
```

- Add a test for behaviour you change. Security-relevant changes (scanner
  rules, sandbox limits, auth, path handling) need a test in
  `tests/security.rs` or next to the code.
- Keep commits focused, with messages that say why.
- Add a line to `CHANGELOG.md` for anything a user would notice.
- Do not change the CLI's JSON output or exit codes (0 ok, 1 failed, 2 invalid
  command line, 3 blocked, 4 not found) without an issue that agrees it.

## Code of conduct

Be respectful and constructive. The AgentSkillsPro organisation's code of
conduct applies to all participation.

## License

By contributing you agree that your contributions are licensed under the
[MIT License](LICENSE).

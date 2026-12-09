# Roadmap

Not in 0.1.0, planned next. Nothing here is available yet.

- **Single sign-on and roles.** OIDC login for the web UI and API, with
  reader / publisher / admin roles instead of one shared API key.
- **Signed packages.** Ed25519 signatures on registry packages, verified on
  install, with keys you control.
- **Helm chart.** Today: the Docker image plus plain Kubernetes manifests (see
  the Kubernetes guide on the website).
- **Shared scanner library.** Publish the scanner as a library crate so other
  tools can use exactly the same rules.
- **Optional ClaudeSkillPro registry connector.** Install from the public
  marketplace through the same `kungfu install` flow, when you choose to.

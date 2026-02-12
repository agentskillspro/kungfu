# Web UI

KungFu includes an embedded Web UI for managing skills, packages, security scans, and monitoring runtime status through a browser.

## Accessing the UI

Start the server and navigate to `/ui`:

```bash
kungfu serve --skills-dir ~/.kungfu/skills
# Web UI available at http://localhost:8400/ui
```

The UI is embedded directly into the binary -- no separate process or static file serving is needed.

## Dashboard

The dashboard provides an overview of your runtime:

- **Total skills** loaded and their execution modes (Script vs WASM)
- **Execution count** across all skills
- **Security summary** (clean/warning/critical counts)
- Quick links to skill details and recent activity

## Skills Management

### Browsing Skills

The Skills view lists all loaded skills with:

- Name, description, and execution mode
- Version information
- Security scan status badge

Click any skill to view its full details, edit its SKILL.md, run it, or trigger a security scan.

### Editing Skills

The built-in editor supports:

- YAML frontmatter editing (metadata, capabilities, schemas)
- Markdown body with preview
- Script file management (add/edit/remove scripts)
- Real-time validation

### Executing Skills

Test skills directly from the UI:

1. Navigate to a skill's detail page
2. Enter JSON input in the execution panel
3. Click "Execute" to run the skill
4. View output, errors, and execution metadata (duration, fuel consumed)

## Package Manager

The Packages view has three tabs:

### Browse Registry

Search for skills across your configured registries:

- **Search** with debounced queries
- **Verified only** filter to show only verified packages
- **Scan on install** toggle for automatic security scanning after install
- Package cards showing name, version, author, downloads, tags, and verified badge
- One-click install with progress modal

### Installed

Manage your installed packages:

- View all installed skills with version and install date
- **Pin** a package to prevent automatic upgrades
- **Upgrade** individual packages or all at once
- **Uninstall** with confirmation

### Registries

Manage your skill registries:

- View configured registries with type, URL, priority, and last sync time
- **Sync** individual registries to refresh their index
- **Update All** to sync every registry
- **Add Registry** with support for standard and GitHub registry types
- **Remove** registries you no longer need

## Security Scanner

The Security view has three tabs:

### Overview

A high-level security dashboard:

- Summary cards showing counts of clean, warning, critical, and not-scanned skills
- Per-skill security status list
- **Scan** button per skill for on-demand scanning
- **Scan All Skills** button in the header

### Scan Results

Detailed findings from security scans:

- Filter by status (All / Clean / Warning / Critical)
- Expandable result cards for each skill
- Each expanded result shows:
    - **Issues** with severity, category, message, file:line, and recommendations
    - **URLs found** with file location and reputation (Safe / Unknown / Malicious)
    - **Pattern matches** with pattern name, description, severity, and matched text

### History

View the scan history timeline for any skill:

- Select a skill from the dropdown
- See all past scans ordered by time
- Each entry shows status, timestamp, summary, and issue categories

## Scan-on-Install

When "Scan on install" is enabled in the Browse Registry tab:

1. Click **Install** on a package
2. The install progress modal shows installation status
3. After install completes, the security scanner runs automatically
4. The scan result is displayed in the modal with a status badge
5. If critical issues are found, a warning is shown (non-blocking)

Scan results are persisted to SQLite (`~/.kungfu/scans.db`) and remain available across server restarts.

## Configuration

The Web UI is always available when running `kungfu serve`. No additional configuration is needed.

The UI communicates with the same REST API documented in the [API Reference](../reference/api.md). If API key authentication is configured, the UI will need the same authentication as any other API client.

## Architecture

The Web UI is built with:

- **Vue 3** with Composition API and TypeScript
- **Tailwind CSS** for styling with dark/light theme support
- **Vite** for development and building
- **rust-embed** to bundle the built assets into the binary

The frontend source is in `web-ui/` and is compiled during `cargo build` via rust-embed's compile-time file inclusion.

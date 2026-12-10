#!/usr/bin/env node
// Regenerate the product screenshots and real CLI output used by the README
// and kungfu.agentskillspro.com.
//
//   npm ci && npm run screenshots -- [--bin ../../target/release/kungfu]
//                                    [--site ../../../kungfu-agentskillspro-com]
//
// Starts a real `kungfu serve` on a throwaway data dir with the starter
// skills plus scripts/screenshots/demo-skills, creates some activity (scans,
// runs, one blocked skill), then captures the web UI with Playwright.

import { spawn, execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import sharp from "sharp";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "../..");
const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : fallback;
};
const bin = resolve(arg("bin", existsSync(join(repo, "target/release/kungfu")) ? join(repo, "target/release/kungfu") : join(repo, "target/debug/kungfu")));
const site = resolve(arg("site", join(repo, "../kungfu-agentskillspro-com")));
const siteShots = join(site, "public/screenshots");
const readmeShots = join(repo, "docs/screenshots");
const cliOut = join(site, "src/data/cli");

if (!existsSync(bin)) throw new Error(`kungfu binary not found at ${bin}; run cargo build --release`);

const freePort = () =>
  new Promise((ok) => {
    const s = createServer();
    s.listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => ok(port));
    });
  });

const work = mkdtempSync(join(tmpdir(), "kungfu-shots-"));
const skills = join(work, "skills");
const data = join(work, "data");
cpSync(join(repo, "starter"), skills, { recursive: true });
cpSync(join(here, "demo-skills"), skills, { recursive: true });

const env = {
  PATH: process.env.PATH,
  HOME: join(work, "home"),
  KUNGFU_DATA_DIR: data,
  KUNGFU_LOG_FORMAT: "json",
  NO_COLOR: "1",
};

// ---------------------------------------------------------------- CLI output
const strip = (s) => s.replace(/\x1b\[[0-9;]*m/g, "");
function cli(args, cwd = work) {
  try {
    return strip(execFileSync(bin, args, { cwd, env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }));
  } catch (e) {
    // Non-zero exit (e.g. scan finding critical issues): progress on stderr
    // comes first on a real terminal, so keep that order.
    return strip((e.stderr || "").split("\n").filter((l) => !l.startsWith("{")).join("\n") + (e.stdout || ""));
  }
}
function captureCli() {
  mkdirSync(cliOut, { recursive: true });
  const show = (cmd, out) => `$ ${cmd}\n${out.trimEnd()}\n`;
  writeFileSync(join(cliOut, "new.txt"), show("kungfu new release-notes", cli(["new", "release-notes"])));
  writeFileSync(join(cliOut, "validate.txt"), show("kungfu validate release-notes", cli(["validate", "release-notes"])));
  writeFileSync(
    join(cliOut, "scan.txt"),
    show("kungfu scan ./invoice-helper", cli(["scan", join(skills, "invoice-helper")]).replaceAll(skills + "/", "./")),
  );
  writeFileSync(
    join(cliOut, "scan-json.txt"),
    show("kungfu scan ./invoice-helper --json", cli(["scan", join(skills, "invoice-helper"), "--json"]).replaceAll(skills + "/", "./")),
  );
  writeFileSync(join(cliOut, "scan-clean.txt"), show("kungfu scan ./contract-review", cli(["scan", join(skills, "contract-review")]).replaceAll(skills + "/", "./")));
  writeFileSync(
    join(cliOut, "test.txt"),
    show(`kungfu test ./hello-python --input '{"name":"Ada"}'`, cli(["test", join(skills, "hello-python"), "--input", '{"name":"Ada"}']).replaceAll(skills + "/", "./")),
  );
  console.log(`CLI output -> ${cliOut}`);
}

// ---------------------------------------------------------------- server
const port = await freePort();
const base = `http://127.0.0.1:${port}`;
const server = spawn(bin, ["serve", "--port", String(port), "--skills-dir", skills, "--no-hot-reload"], {
  env: { ...env, KUNGFU_AUDIT_FILE: join(data, "audit.jsonl"), KUNGFU_SCAN_ENFORCE: "block" },
  stdio: ["ignore", "ignore", "inherit"],
});
const stop = () => server.kill();
process.on("exit", stop);

async function waitReady() {
  for (let i = 0; i < 200; i++) {
    try {
      const r = await fetch(`${base}/ready`);
      if (r.ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error("kungfu did not start");
}

const post = (path, body) =>
  fetch(`${base}${path}`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

async function createActivity() {
  await post("/v1/security/scan-all", {});
  for (const [skill, args] of [
    ["echo-wasm", { message: "hello from the sandbox" }],
    ["hello-python", { name: "Ada" }],
    ["summarize-changes", {}],
    ["invoice-helper", {}], // refused: critical findings and enforce = block
    ["echo-wasm", { message: "second run" }],
    ["contract-review", {}],
  ]) {
    await post("/v1/skills/execute", { skill_name: skill, arguments: args });
  }
}

// ---------------------------------------------------------------- browser
const VIEWS = [
  { file: "web-dashboard", path: "/ui/", wait: "text=Skills" },
  { file: "web-skills", path: "/ui/skills", wait: "text=contract-review" },
  { file: "web-skill-editor", path: "/ui/skills/contract-review/edit", wait: ".cm-editor" },
  { file: "web-security", path: "/ui/skills?tab=security", wait: "text=invoice-helper", action: "security" },
  { file: "web-packages", path: "/ui/agents", wait: "body" },
  { file: "web-audit", path: "/ui/audit", wait: "text=echo-wasm" },
];

async function shoot(browser, theme) {
  for (const scale of [1, 2]) {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: scale, colorScheme: theme });
    await context.addInitScript((t) => localStorage.setItem("theme", t), theme);
    const page = await context.newPage();
    for (const view of VIEWS) {
      await page.goto(base + view.path, { waitUntil: "networkidle" });
      if (view.action === "security") {
        const tab = page.getByRole("button", { name: /security/i }).or(page.getByRole("tab", { name: /security/i }));
        if (await tab.count()) await tab.first().click();
        const row = page.getByText("invoice-helper").first();
        if (await row.count()) await row.click().catch(() => {});
      }
      await page.waitForSelector(view.wait, { timeout: 10_000 }).catch(() => console.warn(`  ${view.file}: '${view.wait}' not found`));
      await page.waitForTimeout(300);
      const png = await page.screenshot({ type: "png" });
      const suffix = scale === 2 ? "@2x" : "";
      const name = `${view.file}${theme === "dark" ? "" : "-light"}${suffix}.webp`;
      const webp = await sharp(png).webp({ quality: 86 }).toBuffer();
      // The repo keeps only the dark 1x set; the site gets every variant
      const dirs = theme === "dark" && scale === 1 ? [siteShots, readmeShots] : [siteShots];
      for (const dir of dirs) {
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, name), webp);
      }
      console.log(`  ${name}`);
    }
    await context.close();
  }
}

// Render real terminal output in a terminal frame (for cli-scan.webp / og.png)
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
function terminalHtml(title, text, width, height) {
  return `<!doctype html><html><body style="margin:0;background:#0d0b14;width:${width}px;height:${height}px;display:flex;align-items:center;justify-content:center;font-family:ui-monospace,Menlo,Consolas,monospace">
  <div style="width:${width - 64}px;border-radius:14px;overflow:hidden;box-shadow:0 30px 60px rgba(0,0,0,.5);border:1px solid #2b2540">
    <div style="background:#1b1726;padding:12px 16px;display:flex;gap:8px;align-items:center;color:#8f88a8;font-size:13px">
      <span style="width:12px;height:12px;border-radius:50%;background:#ff5f57"></span><span style="width:12px;height:12px;border-radius:50%;background:#febc2e"></span><span style="width:12px;height:12px;border-radius:50%;background:#28c840"></span>
      <span style="margin-left:12px">${esc(title)}</span></div>
    <pre style="margin:0;padding:22px 26px;background:#110e1a;color:#e6e1f5;font-size:15px;line-height:1.55;white-space:pre-wrap;max-height:${height - 140}px;overflow:hidden">${esc(text)}</pre>
  </div></body></html>`;
}

async function renderTerminal(browser, file, title, text, width, height, format = "webp") {
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 2 });
  await page.setContent(terminalHtml(title, text, width, height));
  const png = await page.screenshot({ type: "png" });
  await page.close();
  const out = format === "png" ? await sharp(png).resize(width, height).png().toBuffer() : await sharp(png).webp({ quality: 88 }).toBuffer();
  mkdirSync(siteShots, { recursive: true });
  writeFileSync(join(siteShots, file), out);
  mkdirSync(readmeShots, { recursive: true });
  writeFileSync(join(readmeShots, file), out);
  console.log(`  ${file}`);
}

// Social preview: headline + the real security screenshot
async function renderOg(browser) {
  const shot = readFileSync(join(siteShots, "web-security@2x.webp")).toString("base64");
  const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, deviceScaleFactor: 1 });
  await page.setContent(`<!doctype html><html><body style="margin:0;width:1200px;height:630px;overflow:hidden;background:radial-gradient(circle at 20% 0%,#2a1f4d,#0d0b14 60%);font-family:Inter,system-ui,sans-serif;color:#f4f1ff">
    <div style="position:absolute;left:64px;top:72px;width:520px">
      <div style="font-size:22px;letter-spacing:.08em;text-transform:uppercase;color:#a99cf0">kungfu</div>
      <div style="font-size:54px;font-weight:700;line-height:1.08;margin-top:18px">Know a skill is safe before your team runs it.</div>
      <div style="font-size:24px;line-height:1.4;margin-top:24px;color:#c9c2e6">Scan, sandbox and serve Agent Skills on your own servers. Open source, one binary, works offline.</div>
    </div>
    <img src="data:image/webp;base64,${shot}" style="position:absolute;left:640px;top:90px;width:760px;border-radius:14px;box-shadow:0 30px 80px rgba(0,0,0,.6);border:1px solid #3a3160">
  </body></html>`);
  const png = await page.screenshot({ type: "png" });
  await page.close();
  writeFileSync(join(site, "public/og.png"), png);
  console.log("  og.png");
}

try {
  captureCli();
  await waitReady();
  await createActivity();
  const browser = await chromium.launch();
  console.log(`Web UI (${base}) -> ${siteShots}, ${readmeShots}`);
  await shoot(browser, "dark");
  await shoot(browser, "light");
  const scanText = readFileSync(join(cliOut, "scan.txt"), "utf8");
  await renderTerminal(browser, "cli-scan.webp", "kungfu scan", scanText, 1200, 720);
  await renderOg(browser);
  await browser.close();
} finally {
  stop();
  rmSync(work, { recursive: true, force: true });
}

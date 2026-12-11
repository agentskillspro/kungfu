#!/usr/bin/env node
// Turn release archives into npm packages:
//   @agentskillspro/kungfu-<platform>-<arch>   one binary each (os/cpu gated)
//   @agentskillspro/kungfu                     the `kungfu` launcher
//
// node build-packages.mjs --version 0.1.0 --bins <dir with kungfu-<target>.tar.gz|zip> --out <dir>

import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, chmodSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const args = Object.fromEntries(
  process.argv.slice(2).reduce((acc, a, i, all) => (a.startsWith("--") ? [...acc, [a.slice(2), all[i + 1]]] : acc), []),
);
const { version, bins, out } = args;
if (!version || !bins || !out) {
  console.error("usage: build-packages.mjs --version X.Y.Z --bins DIR --out DIR");
  process.exit(2);
}

const TARGETS = {
  "x86_64-unknown-linux-gnu": { os: "linux", cpu: "x64" },
  "aarch64-unknown-linux-gnu": { os: "linux", cpu: "arm64" },
  "x86_64-apple-darwin": { os: "darwin", cpu: "x64" },
  "aarch64-apple-darwin": { os: "darwin", cpu: "arm64" },
  "x86_64-pc-windows-msvc": { os: "win32", cpu: "x64" },
};

const wrapperSrc = resolve(here, "../kungfu");
const wrapperPkg = JSON.parse(readFileSync(join(wrapperSrc, "package.json"), "utf8"));
const common = {
  version,
  license: wrapperPkg.license,
  homepage: wrapperPkg.homepage,
  repository: wrapperPkg.repository,
};

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const optionalDependencies = {};
for (const [target, { os, cpu }] of Object.entries(TARGETS)) {
  const isWin = os === "win32";
  const archive = join(bins, `kungfu-${target}.${isWin ? "zip" : "tar.gz"}`);
  if (!existsSync(archive)) {
    console.warn(`skip ${target}: ${archive} not found`);
    continue;
  }
  const work = mkdtempSync(join(tmpdir(), "kungfu-npm-"));
  if (isWin) execFileSync("unzip", ["-q", archive, "-d", work]);
  else execFileSync("tar", ["-xzf", archive, "-C", work]);

  const name = `@agentskillspro/kungfu-${os}-${cpu}`;
  const dir = join(out, `kungfu-${os}-${cpu}`);
  const exe = isWin ? "kungfu.exe" : "kungfu";
  mkdirSync(join(dir, "bin"), { recursive: true });
  cpSync(join(work, `kungfu-${target}`, exe), join(dir, "bin", exe));
  if (!isWin) chmodSync(join(dir, "bin", exe), 0o755);
  cpSync(join(work, `kungfu-${target}`, "LICENSE"), join(dir, "LICENSE"));
  writeFileSync(
    join(dir, "package.json"),
    JSON.stringify(
      {
        name,
        ...common,
        description: `The kungfu binary for ${os}-${cpu}. Install @agentskillspro/kungfu instead.`,
        os: [os],
        cpu: [cpu],
        files: ["bin", "LICENSE"],
        preferUnplugged: true,
      },
      null,
      2,
    ) + "\n",
  );
  rmSync(work, { recursive: true, force: true });
  optionalDependencies[name] = version;
  console.log(`built ${name}@${version}`);
}

if (Object.keys(optionalDependencies).length === 0) {
  console.error("no binaries found");
  process.exit(1);
}

// The launcher
const wrapperOut = join(out, "kungfu");
cpSync(wrapperSrc, wrapperOut, {
  recursive: true,
  filter: (p) => !p.includes("node_modules") && !p.endsWith("/dist"),
});
const pkg = { ...wrapperPkg, version, optionalDependencies };
writeFileSync(join(wrapperOut, "package.json"), JSON.stringify(pkg, null, 2) + "\n");
execFileSync("npm", ["install", "--no-audit", "--no-fund", "--ignore-scripts", "--omit=optional"], { cwd: wrapperOut, stdio: "inherit" });
execFileSync("npm", ["run", "build"], { cwd: wrapperOut, stdio: "inherit" });
rmSync(join(wrapperOut, "node_modules"), { recursive: true, force: true });
// Already compiled: drop the build hooks, or `npm publish` would rerun tsc
// without the dev dependencies just removed.
const { scripts: _scripts, devDependencies: _dev, ...published } = pkg;
writeFileSync(join(wrapperOut, "package.json"), JSON.stringify(published, null, 2) + "\n");
console.log(`built @agentskillspro/kungfu@${version}`);

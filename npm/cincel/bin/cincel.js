#!/usr/bin/env node
// Runs the native `cincel` binary for this machine, which npm installed as one of the optional
// @cincel-3d/<platform> packages. `npx cincel mcp` serves the MCP tools over stdio.

import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

const require = createRequire(import.meta.url);
const { platforms } = JSON.parse(readFileSync(new URL("../platforms.json", import.meta.url), "utf8"));

/** glibc or musl; Node's own report says which C library it was loaded with. */
function libc() {
  if (process.platform !== "linux") return undefined;
  return process.report.getReport().header.glibcVersionRuntime ? "glibc" : "musl";
}

/** This machine's packages, the matching C library first: a static musl build runs on glibc too. */
function candidates() {
  const own = libc();
  return platforms
    .filter((platform) => platform.os === process.platform && platform.cpu === process.arch)
    .sort((first, second) => Number(second.libc === own) - Number(first.libc === own));
}

function binaryPath() {
  const matching = candidates();
  if (matching.length === 0) {
    throw new Error(`cincel has no build for ${process.platform}-${process.arch}; build it from source with cargo install --git https://github.com/cincel-3d/cincel cincel-cli`);
  }
  for (const platform of matching) {
    try {
      return join(dirname(require.resolve(`${platform.package}/package.json`)), platform.binary);
    } catch {
      // Not installed: npm skips optional packages for other C libraries; try the next one.
    }
  }
  const names = matching.map((platform) => platform.package).join(" or ");
  throw new Error(`cincel's binary package ${names} is missing; reinstall without --omit=optional (or --no-optional)`);
}

let binary;
try {
  binary = binaryPath();
} catch (error) {
  console.error(error.message);
  process.exit(1);
}
const outcome = spawnSync(binary, process.argv.slice(2), { stdio: "inherit", windowsHide: true });
if (outcome.error) {
  console.error(`cannot run ${binary}: ${outcome.error.message}`);
  process.exit(1);
}
process.exit(outcome.status ?? 1);

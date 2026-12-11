// Builds @cincel-3d/engine: compiles crates/cincel-wasm for wasm32 with the dist profile, then
// generates the JavaScript glue with wasm-bindgen (whose version must equal the crate's pin).
// Rust and wasm-bindgen come from the environment; see npm/README.md.

import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const NPM_FOLDER = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(NPM_FOLDER, "..");
const PACKAGE = join(NPM_FOLDER, "engine");
const TARGET = "wasm32-unknown-unknown";
const OUTPUT = join(PACKAGE, "wasm");

function run(command: string, args: string[]): string {
  return execFileSync(command, args, { cwd: ROOT, stdio: ["ignore", "pipe", "inherit"], encoding: "utf8" });
}

function pinnedBindgenVersion(): string {
  const manifest = readFileSync(join(ROOT, "crates", "cincel-wasm", "Cargo.toml"), "utf8");
  const pin = /wasm-bindgen = "=([\d.]+)"/.exec(manifest);
  if (!pin) throw new Error("crates/cincel-wasm/Cargo.toml must pin wasm-bindgen with \"=x.y.z\"");
  return pin[1];
}

function checkBindgen(): void {
  const wanted = pinnedBindgenVersion();
  const installed = run("wasm-bindgen", ["--version"]).trim();
  if (!installed.endsWith(wanted)) {
    throw new Error(`wasm-bindgen ${wanted} is needed, found "${installed}"; run: cargo install wasm-bindgen-cli --version =${wanted} --locked`);
  }
}

/** Wherever Cargo builds: CARGO_TARGET_DIR, a config file's target-dir, or ./target. */
function targetDirectory(): string {
  return JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--no-deps"])).target_directory;
}

checkBindgen();
// Not stripped: stripping also drops the target_features section that wasm-bindgen reads to pick
// the wasm features it may use; it removes the names itself instead (and the file ends up smaller).
run("cargo", ["build", "--profile", "dist", "--config", "profile.dist.strip=false", "--target", TARGET, "-p", "cincel-wasm"]);
const COMPILED = join(targetDirectory(), TARGET, "dist", "cincel_wasm.wasm");
rmSync(OUTPUT, { recursive: true, force: true });
mkdirSync(OUTPUT);
run("wasm-bindgen", ["--target", "web", "--out-dir", OUTPUT, "--no-typescript", "--remove-name-section", "--remove-producers-section", COMPILED]);
for (const license of ["LICENSE-MIT", "LICENSE-APACHE"]) copyFileSync(join(ROOT, license), join(PACKAGE, license));
const megabytes = statSync(join(OUTPUT, "cincel_wasm_bg.wasm")).size / 1e6;
console.log(`@cincel-3d/engine built: wasm ${megabytes.toFixed(2)} MB`);

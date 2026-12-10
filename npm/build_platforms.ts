// Makes one npm package per native build in npm/dist/<package>, from compiled binaries, plus the
// `cincel` launcher package. The release workflow runs it after building every Rust target:
//   node npm/build_platforms.ts <folder with <rust target>/cincel[.exe]> <version>

import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

interface Platform {
  package: string;
  os: string;
  cpu: string;
  libc?: string;
  rust: string;
  binary: string;
}

const NPM_FOLDER = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(NPM_FOLDER, "..");
const LAUNCHER = join(NPM_FOLDER, "cincel");
const OUTPUT = join(NPM_FOLDER, "dist");
const LICENSES = ["LICENSE-MIT", "LICENSE-APACHE"];
const EXECUTABLE_MODE = 0o755;

function writeJson(path: string, value: unknown): void {
  writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
}

function copyLicenses(folder: string): void {
  for (const license of LICENSES) copyFileSync(join(ROOT, license), join(folder, license));
}

function platformPackage(platform: Platform, binaries: string, version: string): void {
  const compiled = join(binaries, platform.rust, platform.binary);
  if (!existsSync(compiled)) throw new Error(`missing binary for ${platform.package}: ${compiled}`);
  const folder = join(OUTPUT, platform.package);
  mkdirSync(folder, { recursive: true });
  copyFileSync(compiled, join(folder, platform.binary));
  chmodSync(join(folder, platform.binary), EXECUTABLE_MODE);
  copyLicenses(folder);
  writeJson(join(folder, "package.json"), {
    name: platform.package,
    version,
    description: `The cincel binary for ${platform.os}-${platform.cpu}${platform.libc ? ` (${platform.libc})` : ""}. Install \`cincel\` instead.`,
    license: "MIT OR Apache-2.0",
    repository: { type: "git", url: "git+https://github.com/cincel-3d/cincel.git" },
    os: [platform.os],
    cpu: [platform.cpu],
    ...(platform.libc ? { libc: [platform.libc] } : {}),
    files: [platform.binary, ...LICENSES],
    preferUnplugged: true,
  });
}

function launcherPackage(platforms: Platform[], version: string): void {
  const folder = join(OUTPUT, "cincel");
  mkdirSync(join(folder, "bin"), { recursive: true });
  for (const file of ["bin/cincel.js", "platforms.json", "README.md"]) copyFileSync(join(LAUNCHER, file), join(folder, file));
  copyLicenses(folder);
  const manifest = JSON.parse(readFileSync(join(LAUNCHER, "package.json"), "utf8"));
  manifest.version = version;
  manifest.optionalDependencies = Object.fromEntries(platforms.map((platform) => [platform.package, version]));
  writeJson(join(folder, "package.json"), manifest);
}

const [binaries, version] = process.argv.slice(2);
if (!binaries || !/^\d+\.\d+\.\d+(-[\w.]+)?$/.test(version ?? "")) {
  throw new Error("usage: node npm/build_platforms.ts <binaries folder> <version, such as 0.1.0>");
}
const { platforms } = JSON.parse(readFileSync(join(LAUNCHER, "platforms.json"), "utf8")) as { platforms: Platform[] };
rmSync(OUTPUT, { recursive: true, force: true });
for (const platform of platforms) platformPackage(platform, resolve(binaries), version);
launcherPackage(platforms, version);
console.log(`npm packages for ${version} in ${OUTPUT}`);

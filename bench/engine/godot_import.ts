// Imports every GLB that `validate_glb.ts --glb-dir` kept into a fresh Godot project, headless, and
// checks that Godot builds each part's mesh with the exported triangle count and, for collider
// exports, the bodies and shapes the export reply promised.
// Usage: node engine/godot_import.ts <godot binary> [--glb-report <glb.json>] [--out <godot.json>]

import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = resolve(fileURLToPath(import.meta.url), "..");
const RESULTS = resolve(HERE, "../results");
const PROJECT_FILE = 'config_version=5\n\n[application]\n\nconfig/name="cincel-import-check"\n';
/** How Godot's OMI_physics_body importer names the body for each motion type. */
const BODY_CLASS: Record<string, string> = { static: "StaticBody3D", kinematic: "AnimatableBody3D", dynamic: "RigidBody3D" };
const RESULT_PREFIX = "CINCEL_RESULTS ";
/** Godot runs can take a while on the first import of many files. */
const GODOT_TIMEOUT_MS = 600_000;

interface GlbOutcome {
  file: string;
  profile: string;
  variant: string;
  reply: string;
  exported: boolean;
}

interface Imported {
  file: string;
  loaded: boolean;
  meshes?: number;
  triangles?: number;
  bodies?: string[];
  shapes?: number;
}

interface Expected {
  triangles: number;
  bodyClass?: string;
  shapes: number;
}

function parseArguments(): { godot: string; glbReport: string; out: string } {
  const [godot, ...rest] = process.argv.slice(2);
  if (!godot) throw new Error("usage: node engine/godot_import.ts <godot binary> [--glb-report <glb.json>] [--out <godot.json>]");
  const flag = (name: string) => (rest.includes(name) ? rest[rest.indexOf(name) + 1] : undefined);
  return { godot, glbReport: resolve(flag("--glb-report") ?? join(RESULTS, "glb.json")), out: resolve(flag("--out") ?? join(RESULTS, "godot.json")) };
}

/** Triangles, body motion and shape count, as the export reply states them. */
function expectedFrom(reply: string): Expected {
  const triangles = Number(/(\d+) tris\)/.exec(reply)?.[1]);
  if (!Number.isFinite(triangles)) throw new Error(`export reply has no triangle count: ${reply}`);
  const collision = /collision \(OMI_physics_body, (\w+)\): (\d+) shapes/.exec(reply);
  if (!collision) return { triangles, shapes: 0 };
  const bodyClass = BODY_CLASS[collision[1]];
  if (!bodyClass) throw new Error(`unknown body motion in export reply: ${collision[1]}`);
  return { triangles, bodyClass, shapes: Number(collision[2]) };
}

function godotRun(godot: string, project: string, args: string[]): { output: string; problems: string[] } {
  const run = spawnSync(godot, ["--headless", "--path", project, ...args], { encoding: "utf8", timeout: GODOT_TIMEOUT_MS });
  if (run.error) throw run.error;
  const output = `${run.stdout}\n${run.stderr}`;
  const problems = output.split("\n").filter((line) => /^\s*(ERROR|WARNING|SCRIPT ERROR)\b/.test(line)).map((line) => line.trim());
  return { output, problems };
}

function differences(imported: Imported | undefined, expected: Expected): string[] {
  if (!imported?.loaded) return ["did not load"];
  const found: string[] = [];
  if (imported.triangles !== expected.triangles) found.push(`triangles ${imported.triangles} (exported ${expected.triangles})`);
  if (imported.shapes !== expected.shapes) found.push(`collision shapes ${imported.shapes} (exported ${expected.shapes})`);
  const wrongBodies = (imported.bodies ?? []).filter((body) => body !== expected.bodyClass);
  if (expected.bodyClass && (imported.bodies ?? []).length === 0) found.push(`no ${expected.bodyClass}`);
  if (wrongBodies.length > 0) found.push(`bodies ${[...new Set(wrongBodies)].join(", ")} (expected ${expected.bodyClass ?? "none"})`);
  return found;
}

function main(): void {
  const { godot, glbReport, out } = parseArguments();
  const report = JSON.parse(readFileSync(glbReport, "utf8")) as { glb_folder: string; outcomes: GlbOutcome[] };
  const exported = report.outcomes.filter((outcome) => outcome.exported);
  const project = mkdtempSync(join(tmpdir(), "cincel-godot-"));
  mkdirSync(join(project, "models"));
  writeFileSync(join(project, "project.godot"), PROJECT_FILE);
  copyFileSync(join(HERE, "godot/check.gd"), join(project, "check.gd"));
  const glbFolder = resolve(dirname(resolve(glbReport)), report.glb_folder);
  for (const outcome of exported) copyFileSync(join(glbFolder, outcome.file), join(project, "models", outcome.file));

  const imported = godotRun(godot, project, ["--import"]);
  const inspected = godotRun(godot, project, ["--script", "res://check.gd"]);
  const resultLine = inspected.output.split("\n").find((line) => line.startsWith(RESULT_PREFIX));
  if (!resultLine) throw new Error(`check.gd printed no results:\n${inspected.output}`);
  const byFile = new Map((JSON.parse(resultLine.slice(RESULT_PREFIX.length)) as Imported[]).map((entry) => [entry.file, entry]));

  const files = exported.map((outcome) => {
    const found = byFile.get(outcome.file);
    return { file: outcome.file, profile: outcome.profile, variant: outcome.variant, imported: found, differences: differences(found, expectedFrom(outcome.reply)) };
  });
  const version = spawnSync(godot, ["--version"], { encoding: "utf8" }).stdout.trim();
  const summary = {
    files: files.length,
    mismatched: files.filter((file) => file.differences.length > 0).length,
    import_problems: imported.problems.length + inspected.problems.length,
  };
  writeFileSync(out, JSON.stringify({ godot: version, summary, problems: [...imported.problems, ...inspected.problems], files }, null, 2) + "\n");
  console.log(JSON.stringify(summary, null, 2));
  for (const file of files.filter((entry) => entry.differences.length > 0)) console.log(`${file.file}: ${file.differences.join("; ")}`);
  if (summary.mismatched > 0 || summary.import_problems > 0) process.exitCode = 1;
}

main();

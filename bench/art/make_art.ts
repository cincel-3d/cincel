// Renders a prop task's concept art (art.png) from its reference script, through a colored GLB and
// Blender's sheet renderer. Hand-made art (the lantern) is kept as it is: name only rendered tasks.
// Usage: node art/make_art.ts [--tasks <folder>] <task id> [more ids...]   (folder default: tasks)

import { execFileSync } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { benchBinary } from "../ai/tasks.ts";

const BENCH = resolve(fileURLToPath(import.meta.url), "../..");
const BLENDER = process.env.BLENDER ?? "C:/Program Files/Blender Foundation/Blender 5.2/blender.exe";

const argv = process.argv.slice(2);
const rootFlag = argv.indexOf("--tasks");
const root = rootFlag < 0 ? join(BENCH, "tasks") : resolve(argv[rootFlag + 1]);
const ids = rootFlag < 0 ? argv : argv.filter((_, index) => index !== rootFlag && index !== rootFlag + 1);
if (ids.length === 0) throw new Error("usage: node art/make_art.ts [--tasks <folder>] <task id> [more ids...]");
const scratch = mkdtempSync(join(tmpdir(), "cincel-art-"));
for (const id of ids) {
  const folder = join(root, id);
  const glb = join(scratch, `${id}.glb`);
  execFileSync(benchBinary(), ["export", join(folder, "reference.ts"), glb], { stdio: "pipe" });
  const title = `${id.toUpperCase().replace(/-/g, " ")} - concept sheet`;
  const renderer = join(BENCH, "art/render_sheet.py");
  execFileSync(BLENDER, ["--background", "--factory-startup", "--python", renderer, "--", glb, join(folder, "art.png"), title], { stdio: "pipe" });
  console.log(`${id}: art.png`);
}

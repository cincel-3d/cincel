// Loads benchmark tasks: each folder holds task.json (prompt and checks), reference.ts (the Cincel
// script that defines the right answer) and optionally art.png. The reference is built on demand
// into reference/, one STL per part, the same shape answers take.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { basename, join } from "node:path";

export type Category = "exact" | "prop" | "assembly" | "edit";

export interface Checks {
  bodies?: number;
  holes?: number;
  /** Bounding-box size in mm. */
  size?: [number, number, number];
  /** Volume IoU (128-cell grid) needed to pass; defaults by category. */
  minIou?: number;
}

export interface Task {
  id: string;
  /** Folder the task came from: the published set or a private hidden one. */
  set: string;
  category: Category;
  level: number;
  /** The first message, then one message per edit, each sent after the model says DONE. */
  messages: string[];
  checks: Checks;
  /** Folder with one STL per reference part. */
  reference: string;
  art?: string;
}

interface TaskFile {
  category: Category;
  level: number;
  prompt: string;
  edits?: string[];
  checks: Checks;
}

const CATEGORIES: Category[] = ["exact", "prop", "assembly", "edit"];
const LOCAL_APP_DATA = process.env.LOCALAPPDATA ?? "";
const CINCEL_BENCH = process.env.CINCEL_BENCH ?? join(LOCAL_APP_DATA, "cincel/target/release/cincel-bench.exe");

function isStale(parts: string, source: string): boolean {
  if (!existsSync(parts)) return true;
  const built = readdirSync(parts).map((name) => statSync(join(parts, name)).mtimeMs);
  return built.length === 0 || Math.min(...built) < statSync(source).mtimeMs;
}

function referenceParts(folder: string): string {
  const script = join(folder, "reference.ts");
  const parts = join(folder, "reference");
  if (!existsSync(script)) throw new Error(`${folder} has no reference.ts`);
  if (isStale(parts, script)) {
    rmSync(parts, { recursive: true, force: true });
    execFileSync(CINCEL_BENCH, ["export", script, join(parts, "{part}.stl")], { stdio: "pipe" });
  }
  return parts;
}

function loadTask(folder: string, set: string): Task {
  const file = JSON.parse(readFileSync(join(folder, "task.json"), "utf8")) as TaskFile;
  if (!CATEGORIES.includes(file.category)) throw new Error(`${folder}: category "${file.category}" is not one of ${CATEGORIES.join(", ")}`);
  if (!file.prompt) throw new Error(`${folder}: task.json has no prompt`);
  const art = join(folder, "art.png");
  return {
    id: basename(folder),
    set,
    category: file.category,
    level: file.level,
    messages: [file.prompt, ...(file.edits ?? [])],
    checks: file.checks ?? {},
    reference: referenceParts(folder),
    art: existsSync(art) ? art : undefined,
  };
}

/** Every task folder under each root (a folder with task.json), sorted by id. */
export function loadTasks(roots: string[], only?: string[]): Task[] {
  const tasks = roots.flatMap((root) => {
    const set = basename(root);
    return readdirSync(root)
      .map((name) => join(root, name))
      .filter((folder) => existsSync(join(folder, "task.json")))
      .map((folder) => loadTask(folder, set));
  });
  const chosen = only ? tasks.filter((task) => only.includes(task.id)) : tasks;
  const missing = (only ?? []).filter((id) => !tasks.some((task) => task.id === id));
  if (missing.length > 0) throw new Error(`no task named ${missing.join(", ")}`);
  return chosen.sort((a, b) => a.id.localeCompare(b.id));
}

export function benchBinary(): string {
  return CINCEL_BENCH;
}

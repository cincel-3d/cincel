// The modeling systems the benchmark compares, each as the MCP server its agent talks to, and the
// system-specific lines of the shared brief. The Cincel binary can be overridden with CINCEL.

import { existsSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import type { ServerCommand } from "../toolbox.ts";
import { RUNTIMES } from "./runtimes.ts";

export interface System {
  name: string;
  server: ServerCommand;
  /** File in `prompts/` with this system's lines of the brief. */
  notes: string;
  /** Why the system cannot run on this machine, or undefined when it can. */
  missing(): string | undefined;
}

const HERE = fileURLToPath(new URL(".", import.meta.url));
const LOCAL_APP_DATA = process.env.LOCALAPPDATA ?? "";
const CINCEL = process.env.CINCEL ?? join(LOCAL_APP_DATA, "cincel/target/release/cincel.exe");
/** Forma runs as a black box at a pinned version (clean-room: only its tools are used). */
const FORMA_PACKAGE = "forma-3d@0.4.6";

function scriptSystem(name: string): System {
  const runtime = RUNTIMES[name];
  return {
    name,
    server: { command: process.execPath, args: [resolve(HERE, "script_server.ts"), name] },
    notes: `${name}.md`,
    missing: () => (existsSync(runtime.executable) ? undefined : `${runtime.executable} not found; set ${runtime.setting}`),
  };
}

export const SYSTEMS: Record<string, System> = {
  cincel: {
    name: "cincel",
    server: { command: CINCEL, args: ["mcp"] },
    notes: "cincel.md",
    missing: () => (existsSync(CINCEL) ? undefined : `${CINCEL} not found; build it (cargo build --release -p cincel-cli) or set CINCEL`),
  },
  forma: {
    name: "forma",
    server: { command: "npx", args: ["--yes", "--package", FORMA_PACKAGE, "forma-mcp"] },
    notes: "forma.md",
    missing: () => undefined,
  },
  blender: scriptSystem("blender"),
  cadquery: scriptSystem("cadquery"),
  threejs: scriptSystem("threejs"),
};

export function systemNamed(name: string): System {
  const system = SYSTEMS[name];
  if (!system) throw new Error(`unknown system "${name}"; expected one of ${Object.keys(SYSTEMS).join(", ")}`);
  const problem = system.missing();
  if (problem) throw new Error(`cannot run ${name}: ${problem}`);
  return system;
}

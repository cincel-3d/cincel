// MCP server for the script-based systems the benchmark compares against Cincel: Blender (bpy),
// CadQuery and three.js. One tool, `run_script`; PNG files the code writes come back as images.
// Usage: node script_server.ts <blender|cadquery|threejs>   (working folder = the run's folder)

import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { z } from "zod";
import { RUNTIMES, type Runtime } from "./runtimes.ts";

/** Same budget for every system: one call may take this long. */
const SCRIPT_TIMEOUT_MS = 240_000;
/** Tail of each stream the model sees; tracebacks end there. */
const OUTPUT_CHARACTERS = 4000;
const MAX_IMAGES = 3;
const MAX_IMAGE_BYTES = 3_000_000;

function tail(text: string): string {
  return text.length <= OUTPUT_CHARACTERS ? text : `…${text.slice(-OUTPUT_CHARACTERS)}`;
}

function newPictures(folder: string, since: number): string[] {
  return readdirSync(folder)
    .filter((name) => name.toLowerCase().endsWith(".png"))
    .filter((name) => {
      const stats = statSync(join(folder, name));
      return stats.mtimeMs >= since && stats.size <= MAX_IMAGE_BYTES;
    })
    .slice(0, MAX_IMAGES);
}

function runScript(runtime: Runtime, folder: string, code: string) {
  const file = join(folder, runtime.scriptFile);
  writeFileSync(file, code);
  const started = Date.now();
  const { command, args } = runtime.command(folder, file);
  const outcome = spawnSync(command, args, { cwd: folder, encoding: "utf8", timeout: SCRIPT_TIMEOUT_MS, maxBuffer: 64 << 20 });
  const timedOut = outcome.error && (outcome.error as NodeJS.ErrnoException).code === "ETIMEDOUT";
  const status = timedOut ? `timed out after ${SCRIPT_TIMEOUT_MS / 1000} s` : `exit code ${outcome.status}`;
  const text = [`${status}`, `stdout:\n${tail(runtime.cleanOutput(outcome.stdout ?? ""))}`, `stderr:\n${tail(outcome.stderr ?? "")}`].join("\n");
  const images = newPictures(folder, started).map((name) => ({
    type: "image" as const,
    data: readFileSync(join(folder, name)).toString("base64"),
    mimeType: "image/png",
  }));
  return { content: [{ type: "text" as const, text }, ...images], isError: timedOut || outcome.status !== 0 };
}

const name = process.argv[2] ?? "";
const runtime = RUNTIMES[name];
if (!runtime) throw new Error(`unknown runtime "${name}"; expected one of ${Object.keys(RUNTIMES).join(", ")}`);
const folder = process.cwd();
const server = new McpServer({ name: `bench-${name}`, version: "1.0.0" });
server.registerTool(
  "run_script",
  { description: runtime.description, inputSchema: { code: z.string().describe(runtime.codeHint) } },
  async ({ code }) => runScript(runtime, folder, code),
);
await server.connect(new StdioServerTransport());

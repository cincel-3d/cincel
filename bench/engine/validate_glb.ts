// Exports every corpus scene through the real MCP server (`cincel mcp`), for every game profile and GLB
// option, and checks each file with the Khronos glTF validator.
// Usage: node engine/validate_glb.ts <cincel binary> [--out <report.json>] [--glb-dir <folder>]
// `--glb-dir` sets where the files go (default `bench/out/glb`, which `godot_import.ts` then reads).

import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import validator from "gltf-validator";

const REPOSITORY = resolve(fileURLToPath(import.meta.url), "../../..");
const SCENES: Record<string, string> = {
  turret: "examples/torreta.ts",
  box: "examples/caja.ts",
  hardware: "bench/engine/scenes/hardware.ts",
  props: "bench/engine/scenes/props.ts",
};
const PROFILES = ["general", "godot", "unity", "roblox"] as const;
/** Every GLB option the export tool offers without reference art. */
const VARIANTS: Record<string, Record<string, unknown>> = {
  flat: {},
  "palette+lods": { paint: "palette", lods: [0.5, 0.25] },
  "pieces collider, dynamic": { collision: "pieces", body: "dynamic" },
  "hull collider, kinematic": { collision: "hull", body: "kinematic" },
  "mesh collider": { collision: "mesh" },
};
/** Enough to list every distinct problem; counts stay exact past it. */
const MAX_ISSUES = 50;

interface ValidatorMessage {
  code: string;
  message: string;
  severity: number;
  pointer?: string;
}

interface Outcome {
  /** File name inside the GLB folder. */
  file: string;
  scene: string;
  profile: string;
  variant: string;
  /** The server's reply: the written file and its notes, or why it refused. */
  reply: string;
  exported: boolean;
  errors?: number;
  warnings?: number;
  infos?: number;
  messages?: ValidatorMessage[];
}

function parseArguments(): { server: string; out: string; glbFolder: string } {
  const [server, ...rest] = process.argv.slice(2);
  if (!server) {
    throw new Error("usage: node engine/validate_glb.ts <cincel binary> [--out <report.json>] [--glb-dir <folder>]");
  }
  const flag = (name: string) => (rest.includes(name) ? rest[rest.indexOf(name) + 1] : undefined);
  const out = flag("--out") ?? join(REPOSITORY, "bench/results/glb.json");
  const glbFolder = flag("--glb-dir") ?? join(REPOSITORY, "bench/out/glb");
  mkdirSync(glbFolder, { recursive: true });
  return { server: resolve(server), out: resolve(out), glbFolder: resolve(glbFolder) };
}

function replyText(result: Awaited<ReturnType<Client["callTool"]>>): string {
  const blocks = (result.content ?? []) as { type: string; text?: string }[];
  return blocks.filter((block) => block.type === "text").map((block) => block.text).join("\n");
}

async function call(client: Client, name: string, args: Record<string, unknown>): Promise<{ ok: boolean; text: string }> {
  const result = await client.callTool({ name, arguments: args });
  return { ok: !result.isError, text: replyText(result) };
}

async function validate(path: string): Promise<Pick<Outcome, "errors" | "warnings" | "infos" | "messages">> {
  const report = await validator.validateBytes(new Uint8Array(readFileSync(path)), { uri: path, maxIssues: MAX_ISSUES });
  const issues = report.issues;
  return { errors: issues.numErrors, warnings: issues.numWarnings, infos: issues.numInfos, messages: issues.messages };
}

/** One server per profile, in its own folder, since switching profiles saves a file there. */
async function exportProfile(server: string, profile: string, folder: string, glbFolder: string): Promise<Outcome[]> {
  const transport = new StdioClientTransport({ command: server, args: ["mcp"], cwd: folder, stderr: "ignore" });
  const client = new Client({ name: "cincel-glb-validation", version: "1.0.0" });
  await client.connect(transport);
  const outcomes: Outcome[] = [];
  try {
    const switched = await call(client, "profile", { name: profile });
    if (!switched.ok) throw new Error(`profile ${profile} refused: ${switched.text}`);
    for (const [scene, file] of Object.entries(SCENES)) {
      const ran = await call(client, "run", { script: readFileSync(join(REPOSITORY, file), "utf8") });
      if (!ran.ok) throw new Error(`${scene} failed to run under ${profile}: ${ran.text}`);
      for (const [variant, options] of Object.entries(VARIANTS)) {
        const file = `${profile}-${scene}-${variant.replace(/[^a-z]+/g, "-")}.glb`;
        const path = join(glbFolder, file);
        const exported = await call(client, "export", { path, ...options });
        // The reply names the absolute path; the report keeps only the file name so it can be shared.
        const reply = exported.text.replaceAll(path, file);
        const outcome: Outcome = { file, scene, profile, variant, reply, exported: exported.ok };
        outcomes.push(exported.ok ? { ...outcome, ...(await validate(path)) } : outcome);
      }
    }
  } finally {
    await client.close();
  }
  return outcomes;
}

function summarize(outcomes: Outcome[]) {
  const validated = outcomes.filter((outcome) => outcome.exported);
  const codes = (severityKey: "errors" | "warnings") =>
    [...new Set(validated.filter((outcome) => (outcome[severityKey] ?? 0) > 0).flatMap((outcome) => outcome.messages!.map((message) => message.code)))];
  return {
    exports: validated.length,
    refused: outcomes.length - validated.length,
    with_errors: validated.filter((outcome) => outcome.errors! > 0).length,
    with_warnings: validated.filter((outcome) => outcome.warnings! > 0).length,
    issue_codes: codes("warnings").concat(codes("errors")),
  };
}

async function main(): Promise<void> {
  const { server, out, glbFolder } = parseArguments();
  const workspace = mkdtempSync(join(tmpdir(), "cincel-profiles-"));
  const outcomes: Outcome[] = [];
  for (const profile of PROFILES) {
    const folder = mkdtempSync(join(workspace, `${profile}-`));
    outcomes.push(...(await exportProfile(server, profile, folder, glbFolder)));
  }
  // Relative to the report, so the report names no folder of the machine that wrote it.
  const glbFolderFromReport = relative(dirname(resolve(out)), glbFolder).replaceAll("\\", "/");
  const report = {
    validator: `gltf-validator ${validator.version()}`,
    glb_folder: glbFolderFromReport,
    summary: summarize(outcomes),
    outcomes,
  };
  writeFileSync(out, JSON.stringify(report, null, 2) + "\n");
  console.log(JSON.stringify(report.summary, null, 2));
  if (report.summary.with_errors > 0) process.exitCode = 1;
}

await main();

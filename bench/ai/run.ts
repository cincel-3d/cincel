// Runs the AI modeling benchmark: every chosen task, several times, on one or more systems, then
// grades each answer and appends one JSON line per run. Prints the summary at the end.
// Usage: node ai/run.ts --system cincel[,blender,...] [--agent api|claude-code|fake]
//   [--model claude-opus-5-5] [--effort high] [--seeds 3] [--tasks tasks[,<hidden dir>]]
//   [--only id,id] [--max-turns 80] [--max-tokens 3000000] [--max-minutes 30]

import { appendFileSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import type { Agent, AgentOutcome, Brief, Limits } from "./agent.ts";
import { ApiAgent, type Effort } from "./api_agent.ts";
import { ClaudeCodeAgent } from "./claude_code_agent.ts";
import { FakeAgent } from "./fake_agent.ts";
import { gradeAnswer, type Grade } from "./grade.ts";
import { costDollars, totalTokens } from "./pricing.ts";
import { printSummary } from "./report.ts";
import { systemNamed, type System } from "./systems/index.ts";
import { loadTasks, type Task } from "./tasks.ts";
import { openToolBox } from "./toolbox.ts";

const BENCH = resolve(fileURLToPath(import.meta.url), "../..");
const PROMPTS = join(BENCH, "ai/prompts");

export interface RunRecord {
  system: string;
  agent: string;
  model: string;
  effort: string;
  task: string;
  set: string;
  category: string;
  level: number;
  seed: number;
  stop: AgentOutcome["stop"];
  detail?: string;
  turns: number;
  toolCalls: number;
  toolErrors: number;
  seconds: number;
  usage: AgentOutcome["usage"];
  tokens: number;
  cost: number;
  reportedCost?: number;
  grade: Grade;
  folder: string;
}

interface Options {
  systems: string[];
  agent: string;
  model: string;
  effort: Effort;
  seeds: number;
  taskRoots: string[];
  only?: string[];
  limits: Limits;
}

function parseOptions(argv: string[]): Options {
  const value = (name: string, fallback?: string) => {
    const index = argv.indexOf(`--${name}`);
    if (index < 0) return fallback;
    const given = argv[index + 1];
    if (given === undefined || given.startsWith("--")) throw new Error(`--${name} needs a value`);
    return given;
  };
  const number = (name: string, fallback: number) => {
    const parsed = Number(value(name, String(fallback)));
    if (!Number.isFinite(parsed) || parsed <= 0) throw new Error(`--${name} must be a positive number`);
    return parsed;
  };
  const systems = value("system")?.split(",");
  if (!systems) throw new Error("--system is required (cincel, forma, blender, cadquery, threejs; comma-separated)");
  return {
    systems,
    agent: value("agent", "api")!,
    model: value("model", "claude-opus-5-5")!,
    effort: value("effort", "high") as Effort,
    seeds: number("seeds", 3),
    taskRoots: value("tasks", "tasks")!.split(",").map((root) => resolve(BENCH, root)),
    only: value("only")?.split(","),
    limits: { maxTurns: number("max-turns", 80), maxTokens: number("max-tokens", 3_000_000), maxSeconds: number("max-minutes", 30) * 60 },
  };
}

function brief(system: System, task: Task, folder: string): Brief {
  const notes = readFileSync(join(PROMPTS, system.notes), "utf8").trim();
  const text = readFileSync(join(PROMPTS, "brief.md"), "utf8").replace("{folder}", folder).replace("{system_notes}", notes);
  return { system: text, messages: task.messages, art: task.art };
}

function makeAgent(options: Options, system: System, task: Task): Agent {
  switch (options.agent) {
    case "api":
      return new ApiAgent(options.model, options.effort);
    case "claude-code":
      return new ClaudeCodeAgent(options.model, options.effort, system.server);
    case "fake":
      return new FakeAgent(system.name, task.reference);
    default:
      throw new Error(`unknown agent "${options.agent}"; expected api, claude-code or fake`);
  }
}

/** Keeps transcripts readable and small: pictures become a note of their size. */
function withoutPictures(transcript: unknown): string {
  return JSON.stringify(transcript, (key, item) => (key === "data" && typeof item === "string" ? `<${item.length} base64 chars>` : item), 1);
}

async function runOnce(options: Options, system: System, task: Task, seed: number, folder: string): Promise<RunRecord> {
  mkdirSync(folder, { recursive: true });
  if (task.art) copyFileSync(task.art, join(folder, "art.png"));
  const agent = makeAgent(options, system, task);
  const box = await openToolBox(system.server, folder);
  let outcome: AgentOutcome;
  try {
    outcome = await agent.solve(brief(system, task, folder), box, folder, options.limits);
  } finally {
    await box.close();
  }
  writeFileSync(join(folder, "transcript.json"), withoutPictures(outcome.transcript));
  const isMeasured = agent.model !== "fake";
  return {
    system: system.name, agent: options.agent, model: agent.model, effort: options.effort,
    task: task.id, set: task.set, category: task.category, level: task.level, seed,
    stop: outcome.stop, detail: outcome.detail, turns: outcome.turns, toolCalls: outcome.toolCalls,
    toolErrors: outcome.toolErrors, seconds: outcome.seconds, usage: outcome.usage,
    tokens: totalTokens(outcome.usage), cost: isMeasured ? costDollars(agent.model, outcome.usage) : 0,
    reportedCost: outcome.reportedCost, grade: gradeAnswer(task, join(folder, "answer")), folder,
  };
}

async function main() {
  const options = parseOptions(process.argv.slice(2));
  const tasks = loadTasks(options.taskRoots, options.only);
  const stamp = new Date().toISOString().replace(/[:.]/g, "-");
  const resultsFolder = join(BENCH, "results/ai");
  mkdirSync(resultsFolder, { recursive: true });
  const resultsFile = join(resultsFolder, `${stamp}-${options.agent}.jsonl`);
  // Every system is checked before the first run, so a missing one cannot score zeros silently.
  const systems = options.systems.map(systemNamed);
  for (const system of systems) {
    for (const task of tasks) {
      for (let seed = 1; seed <= options.seeds; seed++) {
        const folder = join(BENCH, "out/runs", stamp, system.name, task.id, String(seed));
        const record = await runOnce(options, system, task, seed, folder);
        appendFileSync(resultsFile, `${JSON.stringify(record)}\n`);
        const verdict = record.grade.passed ? "pass" : `fail (${record.grade.problem ?? record.grade.checks.filter((check) => !check.passed).map((check) => check.name).join(", ")})`;
        console.log(`${system.name} ${task.id} #${seed}: ${verdict}, IoU ${record.grade.iou.toFixed(3)}, ${record.turns} turns, ${record.tokens} tokens, ${record.seconds.toFixed(1)} s, stop ${record.stop}`);
      }
    }
  }
  console.log(`\nresults: ${resultsFile}\n`);
  printSummary([resultsFile]);
}

await main();

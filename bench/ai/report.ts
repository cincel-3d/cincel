// Summarizes benchmark results per system: pass@k, IoU and Chamfer with 95 % intervals (failed
// runs count as IoU 0 and Chamfer 1), tokens, cost and time, and the concept-art design goals.
// Usage: node ai/report.ts <results.jsonl> [more.jsonl...]

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { RunRecord } from "./run.ts";
import { mean, meanWithInterval, passAtK, type Estimate } from "./stats.ts";

/** Design goals for concept art to game model (DISEÑO.md §2). */
const PROP_GOAL_SECONDS = 600;
const PROP_GOAL_TOKENS = 1_500_000;

function readRecords(files: string[]): RunRecord[] {
  return files.flatMap((file) =>
    readFileSync(file, "utf8").split("\n").filter((line) => line.trim() !== "").map((line) => JSON.parse(line) as RunRecord),
  );
}

function groupBy<T>(items: T[], key: (item: T) => string): Map<string, T[]> {
  const groups = new Map<string, T[]>();
  for (const item of items) groups.set(key(item), [...(groups.get(key(item)) ?? []), item]);
  return groups;
}

/** Mean over tasks of each task's unbiased pass@k; tasks with fewer than k runs are left out. */
function passRate(runs: RunRecord[], k: number): number {
  const perTask = [...groupBy(runs, (run) => run.task).values()].filter((taskRuns) => taskRuns.length >= k);
  return mean(perTask.map((taskRuns) => passAtK(taskRuns.length, taskRuns.filter((run) => run.grade.passed).length, k)));
}

function shown(estimate: Estimate, digits: number): string {
  return `${estimate.mean.toFixed(digits)} [${estimate.low.toFixed(digits)}, ${estimate.high.toFixed(digits)}]`;
}

export interface SystemSummary {
  system: string;
  runs: number;
  tasks: number;
  passAt1: number;
  passAtK: { k: number; rate: number };
  iou: Estimate;
  /** Over models of several parts only (props and assemblies). */
  partIou?: Estimate;
  chamfer: Estimate;
  meanTokens: number;
  meanCost: number;
  meanSeconds: number;
  byCategory: Record<string, number>;
  propGoals?: { runs: number; underTenMinutes: number; underTokenGoal: number; passedWithinBoth: number };
}

export function summarize(records: RunRecord[]): SystemSummary[] {
  const groups = groupBy(records, (run) => `${run.system} · ${run.agent} · ${run.model} · ${run.effort}`);
  return [...groups.entries()].map(([system, runs]) => {
    const k = Math.min(...[...groupBy(runs, (run) => run.task).values()].map((taskRuns) => taskRuns.length));
    const props = runs.filter((run) => run.category === "prop");
    const multipart = runs.filter((run) => run.category === "prop" || run.category === "assembly");
    const byCategory = Object.fromEntries([...groupBy(runs, (run) => run.category).entries()].map(([category, group]) => [category, passRate(group, 1)]));
    return {
      system,
      runs: runs.length,
      tasks: groupBy(runs, (run) => run.task).size,
      passAt1: passRate(runs, 1),
      passAtK: { k, rate: passRate(runs, k) },
      iou: meanWithInterval(runs.map((run) => run.grade.iou)),
      partIou: multipart.length === 0 ? undefined : meanWithInterval(multipart.map((run) => run.grade.partIou)),
      chamfer: meanWithInterval(runs.map((run) => run.grade.chamfer)),
      meanTokens: mean(runs.map((run) => run.tokens)),
      meanCost: mean(runs.map((run) => run.reportedCost ?? run.cost)),
      meanSeconds: mean(runs.map((run) => run.seconds)),
      byCategory,
      propGoals: props.length === 0 ? undefined : {
        runs: props.length,
        underTenMinutes: props.filter((run) => run.seconds < PROP_GOAL_SECONDS).length,
        underTokenGoal: props.filter((run) => run.tokens < PROP_GOAL_TOKENS).length,
        passedWithinBoth: props.filter((run) => run.grade.passed && run.seconds < PROP_GOAL_SECONDS && run.tokens < PROP_GOAL_TOKENS).length,
      },
    };
  });
}

export function printSummary(files: string[]): void {
  for (const summary of summarize(readRecords(files))) {
    console.log(`## ${summary.system}`);
    console.log(`${summary.runs} runs over ${summary.tasks} tasks`);
    const passAtK = summary.passAtK.k > 1 ? `   pass@${summary.passAtK.k} ${summary.passAtK.rate.toFixed(3)}` : "";
    console.log(`pass@1 ${summary.passAt1.toFixed(3)}${passAtK}`);
    const partIou = summary.partIou ? `   part IoU ${shown(summary.partIou, 3)}` : "";
    console.log(`IoU ${shown(summary.iou, 3)}${partIou}   Chamfer/diagonal ${shown(summary.chamfer, 4)}`);
    console.log(`per run: ${Math.round(summary.meanTokens)} tokens, $${summary.meanCost.toFixed(3)}, ${summary.meanSeconds.toFixed(1)} s`);
    console.log(`pass@1 by category: ${Object.entries(summary.byCategory).map(([category, rate]) => `${category} ${rate.toFixed(3)}`).join(", ")}`);
    if (summary.propGoals) {
      const goals = summary.propGoals;
      console.log(`concept art goals: ${goals.underTenMinutes}/${goals.runs} under 10 min, ${goals.underTokenGoal}/${goals.runs} under 1.5 M tokens, ${goals.passedWithinBoth}/${goals.runs} passed within both`);
    }
    console.log("");
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const files = process.argv.slice(2);
  if (files.length === 0) throw new Error("usage: node ai/report.ts <results.jsonl> [more.jsonl...]");
  printSummary(files);
}

// Grades a run's answer folder (one STL per part) against the task's reference with
// `cincel-bench grade`, then applies the task's checks. A missing or broken answer scores IoU 0
// and the worst Chamfer distance.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { benchBinary, type Category, type Task } from "./tasks.ts";

export interface CheckResult {
  name: string;
  passed: boolean;
  detail: string;
}

export interface Grade {
  answered: boolean;
  validSolid: boolean;
  /** Volume IoU on the 128-cell grid; 0 when there is no usable answer. */
  iou: number;
  /** Mean IoU of each reference part with its best answer part; 0 when there is no answer. */
  partIou: number;
  /** Symmetric Chamfer distance relative to the reference's diagonal; 1 when there is no answer. */
  chamfer: number;
  checks: CheckResult[];
  passed: boolean;
  problem?: string;
}

const MIN_IOU: Record<Category, number> = { exact: 0.95, edit: 0.95, assembly: 0.9, prop: 0.85 };
/** Models of several parts need every part in its place, not just the right overall outline. */
const MIN_PART_IOU: Partial<Record<Category, number>> = { assembly: 0.75, prop: 0.65 };
/** Single parts must be edge-manifold; models of several parts may touch where parts meet. */
const ALLOWS_TOUCHING: Record<Category, boolean> = { exact: false, edit: false, assembly: true, prop: true };
const FAILED_CHAMFER = 1;
/** Size checks allow the larger of these: drawing tolerance and tessellation of curved sides. */
const SIZE_TOLERANCE_MM = 0.5;
const SIZE_TOLERANCE_SHARE = 0.01;
const IOU_GRID = "128";

interface GraderFacts {
  valid: boolean;
  closed: boolean;
  bodies: number;
  holes: number;
  size: number[];
}

interface GraderParts {
  reference_count: number;
  answer_count: number;
  mean_iou: number;
}

interface GraderOutput {
  answer: GraderFacts;
  parts: GraderParts;
  iou: Record<string, number>;
  chamfer: number | null;
}

function failed(problem: string, answered: boolean): Grade {
  return { answered, validSolid: false, iou: 0, partIou: 0, chamfer: FAILED_CHAMFER, checks: [], passed: false, problem };
}

function sizeCheck(expected: [number, number, number], actual: number[]): CheckResult {
  const off = expected.map((value, axis) => Math.abs(actual[axis] - value) - Math.max(SIZE_TOLERANCE_MM, value * SIZE_TOLERANCE_SHARE));
  const shown = actual.map((value) => value.toFixed(2)).join(" x ");
  return { name: "size", passed: off.every((excess) => excess <= 0), detail: `${shown} (want ${expected.join(" x ")})` };
}

function countCheck(name: string, expected: number, actual: number): CheckResult {
  return { name, passed: expected === actual, detail: `${actual} (want ${expected})` };
}

export function gradeAnswer(task: Task, answer: string): Grade {
  const hasFiles = existsSync(answer) && readdirSync(answer).some((name) => name.toLowerCase().endsWith(".stl"));
  if (!hasFiles) return failed("no STL in answer/", false);
  let output: GraderOutput;
  try {
    output = JSON.parse(execFileSync(benchBinary(), ["grade", task.reference, answer], { encoding: "utf8" }));
  } catch (error) {
    return failed(`grader refused the answer: ${(error as Error).message.split("\n")[0]}`, true);
  }
  const facts = output.answer;
  const isSound = ALLOWS_TOUCHING[task.category] ? facts.closed : facts.valid;
  const iou = output.iou[IOU_GRID] ?? 0;
  const minIou = task.checks.minIou ?? MIN_IOU[task.category];
  const checks: CheckResult[] = [
    { name: "valid solid", passed: isSound, detail: isSound ? "closed and oriented" : "open, flipped or non-manifold" },
    { name: "iou", passed: iou >= minIou, detail: `${iou.toFixed(3)} (want >= ${minIou})` },
  ];
  if (task.checks.bodies !== undefined) checks.push(countCheck("bodies", task.checks.bodies, facts.bodies));
  if (task.checks.holes !== undefined) checks.push(countCheck("holes", task.checks.holes, facts.holes));
  if (task.checks.size) checks.push(sizeCheck(task.checks.size, facts.size));
  const minPartIou = MIN_PART_IOU[task.category];
  if (minPartIou !== undefined) {
    const { reference_count: expected, answer_count: given, mean_iou: fit } = output.parts;
    checks.push(countCheck("parts", expected, given));
    checks.push({ name: "part fit", passed: fit >= minPartIou, detail: `${fit.toFixed(3)} mean part IoU (want >= ${minPartIou})` });
  }
  return {
    answered: true,
    validSolid: isSound,
    iou,
    partIou: output.parts.mean_iou,
    chamfer: output.chamfer ?? FAILED_CHAMFER,
    checks,
    passed: checks.every((check) => check.passed),
  };
}

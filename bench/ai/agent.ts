// What every agent backend shares: the brief it gets, the limits it runs under, and what it
// reports back for grading and cost.

import type { TokenUsage } from "./pricing.ts";
import type { ToolBox } from "./toolbox.ts";

export interface Brief {
  /** The shared brief with this system's lines filled in. */
  system: string;
  /** Task message, then each edit; the next one is sent after the model says DONE. */
  messages: string[];
  /** Concept art, attached to the first message and also present in the working folder. */
  art?: string;
}

export interface Limits {
  /** Model requests across the whole run. */
  maxTurns: number;
  /** Every token read or written, cached or not. */
  maxTokens: number;
  maxSeconds: number;
}

export type Stop = "done" | "turn-limit" | "token-limit" | "time-limit" | "refusal" | "error";

export interface AgentOutcome {
  usage: TokenUsage;
  turns: number;
  toolCalls: number;
  toolErrors: number;
  seconds: number;
  stop: Stop;
  detail?: string;
  /** Dollars reported by the backend itself, when it reports them (Claude Code does). */
  reportedCost?: number;
  transcript: unknown[];
}

export interface Agent {
  /** Model id, for pricing and the results file. */
  model: string;
  solve(brief: Brief, box: ToolBox, folder: string, limits: Limits): Promise<AgentOutcome>;
}

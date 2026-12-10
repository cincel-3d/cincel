// Agent backend on Claude Code in print mode (`claude -p`), for runs on a Claude subscription
// without an API key. It sees only the system's MCP tools (and Read, to view the art). Its numbers
// include Claude Code's own harness prompt, so compare them only with other Claude Code runs.

import { spawnSync } from "node:child_process";
import type { Agent, AgentOutcome, Brief, Limits, Stop } from "./agent.ts";
import { addUsage, emptyUsage, totalTokens, type TokenUsage } from "./pricing.ts";
import type { ServerCommand, ToolBox } from "./toolbox.ts";

/** The MCP server's name inside Claude Code; its tools are `mcp__system__<tool>`. */
const SERVER_NAME = "system";
const CLAUDE = process.env.CLAUDE ?? "claude";

interface PrintResult {
  session_id: string;
  num_turns: number;
  total_cost_usd: number;
  is_error: boolean;
  subtype: string;
  result?: string;
  usage: { input_tokens: number; output_tokens: number; cache_creation_input_tokens?: number; cache_read_input_tokens?: number };
}

function usageOf(result: PrintResult): TokenUsage {
  return {
    input: result.usage.input_tokens,
    output: result.usage.output_tokens,
    cacheWrite: result.usage.cache_creation_input_tokens ?? 0,
    cacheRead: result.usage.cache_read_input_tokens ?? 0,
  };
}

export class ClaudeCodeAgent implements Agent {
  readonly model: string;
  private readonly effort: string;
  private readonly server: ServerCommand;

  constructor(model: string, effort: string, server: ServerCommand) {
    this.model = model;
    this.effort = effort;
    this.server = server;
  }

  async solve(brief: Brief, _box: ToolBox, folder: string, limits: Limits): Promise<AgentOutcome> {
    const started = Date.now();
    const config = JSON.stringify({ mcpServers: { [SERVER_NAME]: { ...this.server, env: this.server.env ?? {} } } });
    const tools = brief.art ? "Read" : "";
    let usage = emptyUsage();
    let turns = 0;
    let cost = 0;
    let session: string | undefined;
    const transcript: unknown[] = [];
    const finish = (stop: Stop, detail?: string): AgentOutcome => ({
      usage, turns, toolCalls: 0, toolErrors: 0, stop, detail, reportedCost: cost, transcript, seconds: (Date.now() - started) / 1000,
    });

    for (const [index, text] of brief.messages.entries()) {
      const prompt = index === 0 ? `${brief.system}\n\n${text}${brief.art ? "\n\nThe concept art is art.png in the working folder." : ""}` : text;
      const secondsLeft = limits.maxSeconds - (Date.now() - started) / 1000;
      if (secondsLeft <= 0) return finish("time-limit");
      const args = [
        "-p", prompt, "--output-format", "json", "--model", this.model, "--effort", this.effort,
        "--mcp-config", config, "--strict-mcp-config", "--tools", tools,
        "--allowedTools", `mcp__${SERVER_NAME}`, ...(session ? ["--resume", session] : []),
      ];
      // Claude Code refuses to start inside another Claude Code session unless this is unset.
      const env = { ...process.env, CLAUDECODE: "" };
      const run = spawnSync(CLAUDE, args, { cwd: folder, encoding: "utf8", env, timeout: secondsLeft * 1000, shell: process.platform === "win32" });
      if (run.error) return finish("time-limit", run.error.message);
      let result: PrintResult;
      try {
        result = JSON.parse(run.stdout) as PrintResult;
      } catch {
        return finish("error", `claude -p printed no JSON: ${(run.stderr || run.stdout).slice(0, 300)}`);
      }
      transcript.push(result);
      session = result.session_id;
      usage = addUsage(usage, usageOf(result));
      turns += result.num_turns;
      cost += result.total_cost_usd;
      if (result.is_error) return finish("error", result.subtype);
      if (turns >= limits.maxTurns) return finish("turn-limit");
      if (totalTokens(usage) >= limits.maxTokens) return finish("token-limit");
    }
    return finish("done");
  }
}

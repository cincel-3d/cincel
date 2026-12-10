// Agent backend on the Claude API: a manual streaming tool loop (the benchmark needs every
// request's usage and its own turn, token and time limits), with prompt caching on.

import Anthropic from "@anthropic-ai/sdk";
import { readFileSync } from "node:fs";
import type { Agent, AgentOutcome, Brief, Limits, Stop } from "./agent.ts";
import { addUsage, emptyUsage, totalTokens, type TokenUsage } from "./pricing.ts";
import type { ToolBox } from "./toolbox.ts";

export type Effort = "low" | "medium" | "high" | "xhigh" | "max";

const MAX_OUTPUT_TOKENS = 64_000;
/** Consecutive unreadable streams (bad tool JSON or a dropped connection) before giving up. */
const MAX_STREAM_RETRIES = 2;

function firstMessage(brief: Brief): Anthropic.MessageParam {
  if (!brief.art) return { role: "user", content: brief.messages[0] };
  const data = readFileSync(brief.art).toString("base64");
  return {
    role: "user",
    content: [
      { type: "image", source: { type: "base64", media_type: "image/png", data } },
      { type: "text", text: `${brief.messages[0]}\n\nThe concept art above is also in the working folder as art.png.` },
    ],
  };
}

function usageOf(message: Anthropic.Message): TokenUsage {
  return {
    input: message.usage.input_tokens,
    output: message.usage.output_tokens,
    cacheWrite: message.usage.cache_creation_input_tokens ?? 0,
    cacheRead: message.usage.cache_read_input_tokens ?? 0,
  };
}

export class ApiAgent implements Agent {
  private readonly client = new Anthropic();
  readonly model: string;
  private readonly effort: Effort;

  constructor(model: string, effort: Effort) {
    this.model = model;
    this.effort = effort;
  }

  async solve(brief: Brief, box: ToolBox, _folder: string, limits: Limits): Promise<AgentOutcome> {
    const started = Date.now();
    const messages: Anthropic.MessageParam[] = [firstMessage(brief)];
    let nextMessage = 1;
    let usage = emptyUsage();
    let turns = 0;
    let toolCalls = 0;
    let toolErrors = 0;
    let streamRetries = 0;
    const finish = (stop: Stop, detail?: string): AgentOutcome => ({
      usage, turns, toolCalls, toolErrors, stop, detail, seconds: (Date.now() - started) / 1000, transcript: messages,
    });

    while (true) {
      if (turns >= limits.maxTurns) return finish("turn-limit");
      if (totalTokens(usage) >= limits.maxTokens) return finish("token-limit");
      if ((Date.now() - started) / 1000 >= limits.maxSeconds) return finish("time-limit");
      let message: Anthropic.Message;
      try {
        turns++;
        message = await this.client.messages
          .stream({
            model: this.model,
            max_tokens: MAX_OUTPUT_TOKENS,
            system: brief.system,
            tools: box.tools,
            messages,
            output_config: { effort: this.effort },
            cache_control: { type: "ephemeral" },
          })
          .finalMessage();
        streamRetries = 0;
      } catch (error) {
        // API errors (auth, rate limit after the SDK's own retries, bad request) end the run as
        // they are; an unreadable stream is re-issued a few times.
        // Missing or wrong credentials fail every run alike: stop the whole benchmark instead.
        if (error instanceof Anthropic.AuthenticationError || error instanceof Anthropic.PermissionDeniedError) throw error;
        if (error instanceof Anthropic.APIError) return finish("error", `${error.status}: ${error.message}`);
        if (streamRetries++ >= MAX_STREAM_RETRIES) return finish("error", (error as Error).message);
        continue;
      }
      usage = addUsage(usage, usageOf(message));
      if (message.stop_reason === "refusal") return finish("refusal", message.stop_details?.category ?? undefined);
      messages.push({ role: "assistant", content: message.content });
      if (message.stop_reason === "pause_turn") continue;

      const calls = message.content.filter((block): block is Anthropic.ToolUseBlock => block.type === "tool_use");
      if (calls.length > 0 && message.stop_reason === "max_tokens") return finish("error", "tool input cut off at max_tokens");
      if (calls.length === 0) {
        if (nextMessage >= brief.messages.length) return finish("done");
        messages.push({ role: "user", content: brief.messages[nextMessage++] });
        continue;
      }
      const results: Anthropic.ToolResultBlockParam[] = [];
      for (const call of calls) {
        toolCalls++;
        const reply = await box.call(call.name, call.input).catch((error: Error) => ({ content: error.message, isError: true }));
        if (reply.isError) toolErrors++;
        results.push({ type: "tool_result", tool_use_id: call.id, content: reply.content, is_error: reply.isError });
      }
      messages.push({ role: "user", content: results });
    }
  }
}

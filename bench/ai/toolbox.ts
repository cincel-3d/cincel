// The tools a run's agent may call: one MCP server per run (the modeling system under test),
// listed as Claude API tools, with each input checked against the server's schema before the call.

import type Anthropic from "@anthropic-ai/sdk";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { Ajv, type ValidateFunction } from "ajv";
import { Ajv2020 } from "ajv/dist/2020.js";

export interface ServerCommand {
  command: string;
  args: string[];
  env?: Record<string, string>;
}

export interface ToolReply {
  content: Anthropic.ToolResultBlockParam["content"];
  isError: boolean;
}

export interface ToolBox {
  tools: Anthropic.Tool[];
  call(name: string, input: unknown): Promise<ToolReply>;
  close(): Promise<void>;
}

/** Generous: a full Blender start plus a heavy boolean stays well inside it. */
const CALL_TIMEOUT_MS = 300_000;

type McpContent = { type: string; text?: string; data?: string; mimeType?: string };

/** Servers declare their schema dialect; schemars (Cincel) writes 2020-12, many others draft-07. */
const DRAFT_2020 = "https://json-schema.org/draft/2020-12/schema";

const IMAGE_TYPES = new Set(["image/png", "image/jpeg", "image/gif", "image/webp"]);

function toBlock(item: McpContent): Anthropic.TextBlockParam | Anthropic.ImageBlockParam {
  if (item.type === "text") return { type: "text", text: item.text ?? "" };
  if (item.type === "image" && item.data && item.mimeType && IMAGE_TYPES.has(item.mimeType)) {
    const mediaType = item.mimeType as Anthropic.Base64ImageSource["media_type"];
    return { type: "image", source: { type: "base64", media_type: mediaType, data: item.data } };
  }
  // Resources and other kinds reach the model as their JSON, never silently dropped.
  return { type: "text", text: JSON.stringify(item) };
}

/** Starts the server in `folder` (the run's working folder) and lists its tools. */
export async function openToolBox(server: ServerCommand, folder: string): Promise<ToolBox> {
  const transport = new StdioClientTransport({
    command: server.command,
    args: server.args,
    cwd: folder,
    env: { ...(process.env as Record<string, string>), ...server.env },
    stderr: "ignore",
  });
  const client = new Client({ name: "cincel-ai-bench", version: "1.0.0" });
  await client.connect(transport);
  const listed = (await client.listTools()).tools;
  const draft07 = new Ajv({ strict: false, allErrors: true, validateFormats: false });
  const draft2020 = new Ajv2020({ strict: false, allErrors: true, validateFormats: false });
  const validators = new Map<string, { ajv: Ajv; validate: ValidateFunction }>();
  const tools: Anthropic.Tool[] = listed.map((tool) => {
    const ajv = tool.inputSchema.$schema === DRAFT_2020 ? draft2020 : draft07;
    validators.set(tool.name, { ajv, validate: ajv.compile(tool.inputSchema) });
    return {
      name: tool.name,
      description: tool.description ?? "",
      input_schema: tool.inputSchema as Anthropic.Tool.InputSchema,
      // Scripts can be long; stream them as written. Inputs are validated below instead.
      eager_input_streaming: true,
    };
  });

  async function call(name: string, input: unknown): Promise<ToolReply> {
    const validator = validators.get(name);
    if (!validator) return { content: `unknown tool "${name}"`, isError: true };
    const { ajv, validate } = validator;
    if (!validate(input)) {
      const problems = ajv.errorsText(validate.errors);
      return { content: JSON.stringify({ INVALID_INPUT: problems, input }), isError: true };
    }
    const result = await client.callTool({ name, arguments: input as Record<string, unknown> }, undefined, {
      timeout: CALL_TIMEOUT_MS,
    });
    const content = (result.content as McpContent[]).map(toBlock);
    return { content, isError: result.isError === true };
  }

  return { tools, call, close: () => client.close() };
}

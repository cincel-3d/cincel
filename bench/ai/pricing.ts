// Dollar cost of a run from its token counts, per model (Anthropic first-party prices, 2026-11).
// Cache writes use the 5-minute TTL (1.25x input); cache reads use each model's listed price.

export interface TokenUsage {
  input: number;
  output: number;
  cacheWrite: number;
  cacheRead: number;
}

interface Price {
  /** Dollars per million tokens. */
  input: number;
  output: number;
  cacheRead: number;
}

const CACHE_WRITE_FACTOR = 1.25;
const PER_MILLION = 1_000_000;

const PRICES: Record<string, Price> = {
  "claude-fable-5-2": { input: 8, output: 40, cacheRead: 0.2 },
  "claude-opus-5-5": { input: 4, output: 20, cacheRead: 0.2 },
  "claude-sonnet-5-5": { input: 2, output: 10, cacheRead: 0.1 },
  "claude-haiku-5-5": { input: 0.1, output: 0.5, cacheRead: 0.01 },
};

export function emptyUsage(): TokenUsage {
  return { input: 0, output: 0, cacheWrite: 0, cacheRead: 0 };
}

export function addUsage(total: TokenUsage, more: TokenUsage): TokenUsage {
  return {
    input: total.input + more.input,
    output: total.output + more.output,
    cacheWrite: total.cacheWrite + more.cacheWrite,
    cacheRead: total.cacheRead + more.cacheRead,
  };
}

/** Every token the model read or wrote, cached or not: the figure the design goals cap. */
export function totalTokens(usage: TokenUsage): number {
  return usage.input + usage.output + usage.cacheWrite + usage.cacheRead;
}

export function costDollars(model: string, usage: TokenUsage): number {
  const price = PRICES[model];
  if (!price) throw new Error(`no price for model "${model}"; known: ${Object.keys(PRICES).join(", ")}`);
  const dollars =
    usage.input * price.input +
    usage.output * price.output +
    usage.cacheWrite * price.input * CACHE_WRITE_FACTOR +
    usage.cacheRead * price.cacheRead;
  return dollars / PER_MILLION;
}

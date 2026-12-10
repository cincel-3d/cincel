// Statistics for the report: unbiased pass@k, means with bootstrap confidence intervals.

/** Bootstrap resamples; enough for a stable 95 % interval on a few dozen runs. */
const RESAMPLES = 2000;
const CONFIDENCE = 0.95;
/** Fixed so the same results always print the same intervals. */
const BOOTSTRAP_SEED = 20261209;

/** Chen et al. (2021): chance that at least one of k draws from n runs (c correct) passes. */
export function passAtK(n: number, c: number, k: number): number {
  if (k > n) throw new Error(`pass@${k} needs at least ${k} runs, got ${n}`);
  if (n - c < k) return 1;
  let allFail = 1;
  for (let i = n - c + 1; i <= n; i++) allFail *= 1 - k / i;
  return 1 - allFail;
}

export function mean(values: number[]): number {
  if (values.length === 0) return Number.NaN;
  return values.reduce((sum, value) => sum + value, 0) / values.length;
}

/** Small, seedable generator (mulberry32): the bootstrap must be repeatable. */
function generator(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export interface Estimate {
  mean: number;
  low: number;
  high: number;
}

/** Percentile bootstrap interval of the mean. */
export function meanWithInterval(values: number[]): Estimate {
  if (values.length === 0) return { mean: Number.NaN, low: Number.NaN, high: Number.NaN };
  const random = generator(BOOTSTRAP_SEED);
  const means: number[] = [];
  for (let resample = 0; resample < RESAMPLES; resample++) {
    let sum = 0;
    for (let draw = 0; draw < values.length; draw++) sum += values[Math.floor(random() * values.length)];
    means.push(sum / values.length);
  }
  means.sort((a, b) => a - b);
  const tail = (1 - CONFIDENCE) / 2;
  return {
    mean: mean(values),
    low: means[Math.floor(tail * (RESAMPLES - 1))],
    high: means[Math.ceil((1 - tail) * (RESAMPLES - 1))],
  };
}

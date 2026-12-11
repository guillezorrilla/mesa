import type { Agent } from '../agents/names.js';

/** One native provider usage reading, tied to a Mesa session without copying prompt content. */
export type UsageRecord = {
  id: string;
  session: string;
  agent: Agent;
  nativeSessionId: string;
  model?: string;
  at: string;
  source: 'claude-transcript' | 'codex-rollout';
  /** A tier other than the standard one (`fast`, `priority`, `geo-us`), joined by `+`. */
  tier?: string;
  tokens: {
    input: number | null;
    output: number | null;
    cacheRead: number | null;
    cacheWrite: number | null;
    cacheWrite5m: number | null;
    cacheWrite1h: number | null;
  };
  /** Set when the usage service reports the row (usage/pricing.ts), so prices apply to history. */
  priceVersion: string | null;
  estimatedCostUsd: number | null;
};

export type UsageReport = {
  rows: UsageRecord[];
  unknown: { session: string; reason: string }[];
  periods: Record<'today' | '7d' | '30d' | '90d' | 'month', UsageTotals>;
  alerts: { period: 'today' | '7d' | 'month'; thresholdUsd: number; knownCostUsd: number }[];
  /** Each local day of the last 90, with its totals split by provider and model. */
  daily: { day: string; totals: UsageTotals; models: UsageBreakdown }[];
  breakdown: UsageBreakdown;
  /** The same 90 days per provider, so a provider's total is never summed by a reader. */
  agents: { agent: UsageRecord['agent']; totals: UsageTotals }[];
};

export type UsageBreakdown = {
  agent: UsageRecord['agent'];
  model: string;
  totals: UsageTotals;
}[];

export type UsageTotals = {
  events: number;
  input: number | null;
  output: number | null;
  cacheRead: number | null;
  cacheWrite: number | null;
  estimatedCostUsd: number | null;
  /**
   * How many sessions the estimated cost leaves out in part or whole: a reading with no price, or a
   * session whose usage could not be read. Above 0, the totals are partial.
   */
  excluded: number;
};

export const count = (value: unknown): number | null =>
  typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 ? value : null;

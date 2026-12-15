// What `mesa usage limits --json` answers (#1314): each installed agent's Plan limits (CONTEXT.md),
// tightest first, or a status in words when it has no numbers, never zero. The app's status bar
// and Usage read it, and the phone's Usage tab through its `usage` call (phone/protocol/usage.ts).
import { z } from 'zod';

/** One window of an agent's plan limit, as `mesa usage limits` reads it. */
export const planLimitWindow = z.object({
  label: z.string(),
  /** `5h`, `daily`, `weekly`, or `weekly-model` for one model's week. */
  kind: z.string(),
  model: z.string().optional(),
  /** What a person calls the window: `5-hour`, `Daily`, `Weekly`, `Opus weekly`. */
  window: z.string(),
  percent: z.number(),
  /** When it resets, an ISO time. */
  resets: z.string().optional(),
  /** Seconds from the reading's answer to its reset. */
  resetsIn: z.number().optional(),
  /** When this limit was read, when that is not when the agent's reading was. */
  at: z.string().optional(),
});
export type PlanLimitWindow = z.infer<typeof planLimitWindow>;

/** The statuses of an installed agent with no numbers; a string, so a newer Mac's still reads. */
export type LimitStatus = 'loading' | 'not-signed-in' | 'unavailable' | 'no-data';

/** One installed agent's limits, or its `status` (and `reason`) when it has none. */
export const agentLimits = z.object({
  agent: z.string(),
  name: z.string(),
  plan: z.string().optional(),
  /** Credits left, as the agent reports them (`"12.5"`, `"unlimited"`); absent, never zero. */
  balance: z.string().optional(),
  /** When the balance was read, when that is not when the reading was. */
  balanceAt: z.string().optional(),
  /** When the reading was taken, an ISO time. */
  at: z.string().optional(),
  stale: z.boolean().optional(),
  limits: z.array(planLimitWindow).optional(),
  /** The windows (`5-hour`) whose reset has passed since they were read: their percent is not known. */
  resetSince: z.array(z.string()).optional(),
  /** The limit closest to full. */
  tightest: planLimitWindow.optional(),
  status: z.string().optional(),
  reason: z.string().optional(),
  /** Where the numbers came from: `poll` (the provider, ADR-0038), `/usage` or `rateLimits` (a session), `agy /usage`. */
  source: z.string().optional(),
  /** Codex's earned rate-limit reset credits, from a poll: how many, when the next expires, and when
   * they were read, when that is not when the reading was. */
  resetCredits: z
    .object({
      available: z.number(),
      nextExpires: z.string().optional(),
      at: z.string().optional(),
    })
    .optional(),
  /** The last poll's failure, while the numbers come from elsewhere or are its last good ones. */
  poll: z.object({ status: z.string(), reason: z.string().optional() }).optional(),
});
export type AgentLimits = z.infer<typeof agentLimits>;

/** `mesa usage limits --json`: agents tightest first, and with --refresh or --poll what was asked. */
export type PlanLimitsReport = {
  agents: AgentLimits[];
  refreshed?: { agent: string; read: boolean; reason?: string; session?: string }[];
};

/** `mesa usage reset codex --yes --json`: the outcome of one reset credit, in words. */
export type ResetOutcome = {
  agent: 'codex';
  outcome: 'reset' | 'nothing-eligible' | 'no-credit' | 'already-applied';
  words: string;
  attempt: string;
  retried: boolean;
};

/** A plan limit's tone: amber from 80% used, red from 95% (#1315); the app's and the phone's bars. */
export const limitTone = (percent: number) =>
  percent >= 95 ? 'red' : percent >= 80 ? 'amber' : 'normal';

/** `5m`, `2h 14m`, `4d 2h`: a span to the minute, as `mesa usage limits` writes one. */
export function spanText(ms: number) {
  const minutes = Math.max(0, Math.floor(ms / 60_000));
  const [d, h, m] = [Math.floor(minutes / 1440), Math.floor(minutes / 60) % 24, minutes % 60];
  return d ? `${d}d ${h}h` : h ? `${h}h ${m}m` : `${m}m`;
}

/** What an installed agent with no numbers shows instead, never a zero (orca's status words). */
export function limitStatusText(agent: Pick<AgentLimits, 'status' | 'reason'>) {
  if (agent.status === 'loading') return 'Loading usage...';
  if (agent.status === 'not-signed-in') return 'Not signed in';
  if (agent.status === 'unavailable')
    return agent.reason ? `Usage unavailable: ${agent.reason}` : 'Usage unavailable';
  return agent.reason ?? 'No usage data';
}

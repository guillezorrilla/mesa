// Claude Code's `/usage` reply read as data (#1218), as the CLI's JSON carries it: `usageReport`
// on `mesa sessions controls`, `usage` on a `/usage` command item of the chat. Rust reads the
// reply (rust/mesa-core/src/usage/limits/plan_usage.rs), the one reader of that text (#1314).

/** One limit: its label, how much is used, and when it resets as the agent wrote it. */
export type PlanLimit = { label: string; percent: number; resets?: string };

/** One line under a window: a share of its usage and what it says, or a line of text alone. */
export type PlanUsageLine = { percent?: number; text: string };

/** One window of what contributes to usage (`Last 24h · 594 requests · 24 sessions`). */
export type PlanUsageWindow = { title: string; lines: PlanUsageLine[] };

export type PlanUsage = {
  /** The lines before the limits: which plan or account pays. */
  notes: string[];
  limits: PlanLimit[];
  /** What contributes to usage: its heading, the lines under it, then each window. */
  contributors: { heading?: string; notes: string[]; windows: PlanUsageWindow[] };
};

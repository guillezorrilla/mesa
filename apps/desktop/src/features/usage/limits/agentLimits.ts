import type { AgentLimits, PlanLimitWindow } from '@mesa/core';
import type { BarLayout, ChipStyle } from '../statusBar/statusBarFit';

/** A reading older than this shows dimmed, with its age (#1315). */
const STALE_MS = 15 * 60_000;

/** Whether an agent's reading, or one limit's own, is older than STALE_MS. */
export const isStale = (agent: Pick<AgentLimits, 'at'>, now: number) =>
  !!agent.at && now - Date.parse(agent.at) > STALE_MS;

/** An agent's limit closest to full, else its first. */
export const tightestOf = (agent: AgentLimits) => agent.tightest ?? agent.limits?.[0];

/**
 * The limit a chip stands for. Claude Code's and Codex's is the plan's 5-hour one, as it runs out
 * first, but its Weekly once that is used up, as nothing runs until it resets, or with no 5-hour
 * reading; a model's own limit and Extra usage never are while the plan has either. Antigravity's,
 * whose windows are each a model group's, and a Detailed chip's, which shows every window, is the
 * tightest.
 */
export function standingLimit(agent: AgentLimits, style: ChipStyle) {
  const tightest = tightestOf(agent);
  if (style === 'detailed' || agent.agent === 'antigravity') return tightest;
  const plan = (kind: string) => agent.limits?.find((limit) => limit.kind === kind && !limit.model);
  const weekly = plan('weekly');
  if (weekly && weekly.percent >= 100) return weekly;
  return plan('5h') ?? weekly ?? tightest;
}

/** The windows an agent shows: every one when Detailed, else `one` alone. */
export function windowsShown(
  agent: AgentLimits,
  style: BarLayout | ChipStyle,
  one: PlanLimitWindow | undefined,
) {
  if (style === 'detailed') return agent.limits ?? [];
  return one ? [one] : [];
}

/** The soonest reset among an agent's limits, an ISO time. */
export const soonestReset = (agent: AgentLimits) =>
  agent.limits
    ?.map((limit) => limit.resets)
    .filter((resets): resets is string => !!resets)
    .sort((a, b) => Date.parse(a) - Date.parse(b))[0];

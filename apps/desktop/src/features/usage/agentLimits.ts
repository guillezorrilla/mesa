import type { AgentLimits } from '@mesa/core';
import type { BarLayout, ChipStyle } from './statusBarFit';

/** A reading older than this shows dimmed, with its age (#1315). */
const STALE_MS = 15 * 60_000;

/** Whether an agent's reading, or one limit's own, is older than STALE_MS. */
export const isStale = (agent: Pick<AgentLimits, 'at'>, now: number) =>
  !!agent.at && now - Date.parse(agent.at) > STALE_MS;

/** The limit that stands for an agent: its tightest, else its first. */
export const tightestOf = (agent: AgentLimits) => agent.tightest ?? agent.limits?.[0];

/** The windows an agent shows: every one when Detailed, else the limit that stands for it. */
export function windowsShown(agent: AgentLimits, style: BarLayout | ChipStyle) {
  if (style === 'detailed') return agent.limits ?? [];
  const tightest = tightestOf(agent);
  return tightest ? [tightest] : [];
}

/** The soonest reset among an agent's limits, an ISO time. */
export const soonestReset = (agent: AgentLimits) =>
  agent.limits
    ?.map((limit) => limit.resets)
    .filter((resets): resets is string => !!resets)
    .sort((a, b) => Date.parse(a) - Date.parse(b))[0];

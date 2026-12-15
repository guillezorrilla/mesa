import type { AgentLimits, PlanLimitWindow } from '@mesa/core';
import { spanText } from '@mesa/core/browser';
import type { LimitGauge } from './PlanLimitList';

/** A reading older than this shows dimmed, with its age (#1315). */
export const STALE_MS = 15 * 60_000;

/** `in 2h 14m, 3:40 PM`, or a day or more ahead `in 4d 2h, Sat 6:00 PM`: when a limit resets. */
export function resetText(resets: string, now: number) {
  const at = new Date(resets);
  const ms = at.getTime() - now;
  const clock = at.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  const day = ms >= 86_400_000 ? `${at.toLocaleDateString([], { weekday: 'short' })} ` : '';
  return `in ${spanText(ms)}, ${day}${clock}`;
}

/** One window as its gauge shows it: its name, percent, and when it resets. */
export const gaugeOf = (limit: PlanLimitWindow, now: number): LimitGauge => ({
  label: limit.window,
  percent: limit.percent,
  resets: limit.resets ? resetText(limit.resets, now) : undefined,
});

/** Whether an agent's reading is older than STALE_MS. */
export const isStale = (agent: AgentLimits, now: number) =>
  !!agent.at && now - Date.parse(agent.at) > STALE_MS;

/** An agent's credits as it reports them, unavailable rather than zero. */
export const balanceText = (balance: string) =>
  balance === 'unlimited' ? 'Unlimited credits' : `Balance ${balance} credits`;

/** The soonest reset among an agent's limits, an ISO time. */
export const soonestReset = (agent: AgentLimits) =>
  agent.limits
    ?.map((limit) => limit.resets)
    .filter((resets): resets is string => !!resets)
    .sort((a, b) => Date.parse(a) - Date.parse(b))[0];

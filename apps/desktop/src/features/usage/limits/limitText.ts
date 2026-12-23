import type { AgentLimits, PlanLimitWindow } from '@mesa/core';
import { limitStatusText, spanText, timeAgo } from '@mesa/core/browser';

/** `in 2h 14m`: how far ahead a reset is. */
export const resetsIn = (resets: string, now: number) => `in ${spanText(Date.parse(resets) - now)}`;

/** `in 2h 14m, 3:40 PM`, or a day or more ahead `in 4d 2h, Sat 6:00 PM`: when a limit resets. */
export function resetText(resets: string, now: number) {
  const at = new Date(resets);
  const ms = at.getTime() - now;
  const clock = at.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  const day = ms >= 86_400_000 ? `${at.toLocaleDateString([], { weekday: 'short' })} ` : '';
  return `${resetsIn(resets, now)}, ${day}${clock}`;
}

/** One plan limit as a gauge shows it: its name, percent used, and when it resets in words. */
export type LimitGauge = { label: string; percent: number; resets?: string };

/** One window as its gauge shows it: its name, percent, and when it resets. */
export const gaugeOf = (limit: PlanLimitWindow, now: number): LimitGauge => ({
  label: limit.window,
  percent: limit.percent,
  resets: limit.resets ? resetText(limit.resets, now) : undefined,
});

/** An agent's credits as it reports them, unavailable rather than zero. */
export const balanceText = (balance: string) =>
  balance === 'unlimited' ? 'Unlimited credits' : `Balance ${balance} credits`;

/** Why an agent's last check failed, in words, unless its status says so already. */
export function failedCheckText(agent: AgentLimits) {
  if (!agent.poll) return undefined;
  const words = limitStatusText(agent.poll);
  return agent.limits?.length || words !== limitStatusText(agent)
    ? `Last check: ${words}`
    : undefined;
}

/** `Opus weekly read 40m ago`: the `windows` read before the rest of their agent's reading. */
export const olderWindowsText = (windows: readonly PlanLimitWindow[], now: number) =>
  windows
    .flatMap((limit) => (limit.at ? [`${limit.window} read ${timeAgo(limit.at, now)}`] : []))
    .join(', ');

/** `read 4m ago`, `read 2 to 11m ago`: how old the agents' readings are, if any has one. */
export function readAges(agents: readonly AgentLimits[], now: number) {
  const ages = agents.flatMap((agent) =>
    agent.at ? [Math.max(0, Math.floor((now - Date.parse(agent.at)) / 60_000))] : [],
  );
  if (!ages.length) return '';
  const [low, high] = [Math.min(...ages), Math.max(...ages)];
  return low === high ? `read ${low}m ago` : `read ${low} to ${high}m ago`;
}

/** What shows in place of the agents when none is installed. */
export const NO_AGENTS = 'No Claude Code, Codex or Antigravity is installed.';

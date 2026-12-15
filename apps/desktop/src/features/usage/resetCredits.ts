import type { AgentLimits } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';

/** `1 reset`, `2 resets`. */
export const resetsText = (count: number) => `${count} reset${count === 1 ? '' : 's'}`;

/** The plan-wide limit a Codex reset credit refills that is hit, if any. */
export const hitWindow = (agent: AgentLimits) =>
  agent.limits?.find((limit) => !limit.model && limit.percent >= 100);

/** `2 resets available, next expires Fri`; past this week, its date (`Dec 26`); then when they were
 * read, when that was before the limits. */
export function availableText(credits: NonNullable<AgentLimits['resetCredits']>) {
  const at = credits.nextExpires ? new Date(credits.nextExpires) : undefined;
  const thisWeek = at && at.getTime() - Date.now() < 6 * 86_400_000;
  const day = at?.toLocaleDateString(
    [],
    thisWeek ? { weekday: 'short' } : { month: 'short', day: 'numeric' },
  );
  const read = credits.at ? `, read ${timeAgo(credits.at, Date.now())}` : '';
  return `${resetsText(credits.available)} available${day ? `, next expires ${day}` : ''}${read}`;
}

/** Each outcome's title in the toast, before the CLI's words. */
export const OUTCOME_TITLES = {
  reset: 'Reset used',
  'nothing-eligible': 'Nothing to reset',
  'no-credit': 'No reset credit left',
  'already-applied': 'Reset already applied',
} as const;

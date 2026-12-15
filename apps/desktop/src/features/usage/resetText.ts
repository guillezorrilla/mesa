import type { AgentLimits } from '@mesa/core';

/** `1 reset`, `2 resets`. */
export const resetsText = (count: number) => `${count} reset${count === 1 ? '' : 's'}`;

/** The plan-wide limit a Codex reset credit refills that is hit, if any. */
export const hitWindow = (agent: AgentLimits) =>
  agent.limits?.find((limit) => !limit.model && limit.percent >= 100);

/** `2 resets available, next expires Fri`. */
export function availableText(credits: NonNullable<AgentLimits['resetCredits']>) {
  const day =
    credits.nextExpires &&
    new Date(credits.nextExpires).toLocaleDateString([], { weekday: 'short' });
  return `${resetsText(credits.available)} available${day ? `, next expires ${day}` : ''}`;
}

/** Each outcome's title in the toast, before the CLI's words. */
export const OUTCOME_TITLES = {
  reset: 'Reset used',
  'nothing-eligible': 'Nothing to reset',
  'no-credit': 'No reset credit left',
  'already-applied': 'Reset already applied',
} as const;

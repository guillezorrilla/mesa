import type { BotRuns } from '@mesa/core';
import { money, shortAgo } from '@mesa/core/browser';

/** The intervals of a Heartbeat (rust/mesa-core/src/bots/proactive.rs). */
export const EVERY = [
  ['30m', 'Every 30 minutes'],
  ['1h', 'Every hour'],
  ['2h', 'Every 2 hours'],
  ['4h', 'Every 4 hours'],
] as const;

export const ENDS: Record<NonNullable<BotRuns['last']>['status'], string> = {
  pending: 'waits for your yes',
  queued: 'waits',
  running: 'running',
  done: 'done',
  failed: 'failed',
  cancelled: 'cancelled',
  skipped: 'skipped',
};

/** A coming time as a person says it: 13:00, tomorrow 9:00, Monday 9:00, else its date. */
export function nextAt(iso: string, now: number) {
  const at = new Date(iso);
  const time = at.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
  const days = Math.round(
    (new Date(at).setHours(0, 0, 0, 0) - new Date(now).setHours(0, 0, 0, 0)) / 86_400_000,
  );
  if (days <= 0) return time;
  if (days === 1) return `tomorrow ${time}`;
  return days < 7
    ? `${at.toLocaleDateString(undefined, { weekday: 'long' })} ${time}`
    : `${at.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })} ${time}`;
}

/** When a rule runs next and how its last run went, in one line. */
export const runWords = ({ next, last }: BotRuns, now: number) =>
  [
    next && `Next ${nextAt(next, now)}.`,
    last
      ? `Last ${shortAgo(last.at, now)}: ${[ENDS[last.status], last.reason].filter(Boolean).join(', ')}`
      : 'Not run yet',
  ]
    .filter(Boolean)
    .join(' ');

/** What a rule costs a week, estimated; undefined before a wake of it was read. */
export const costWords = ({ weeklyCost }: BotRuns) =>
  weeklyCost && weeklyCost.estimatedCostUsd !== null
    ? `${money(weeklyCost.estimatedCostUsd)} a week`
    : undefined;

import type { BotRuns } from '@mesa/core';
import { money, shortAgo } from '@mesa/core/browser';
import { checkWords } from '../checkResult';
import { nextAt } from '../when';

/** The intervals of a Heartbeat (rust/mesa-core/src/bots/goals/proactive.rs). */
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

/** When a rule runs next and how its last run went, in one line. */
export const runWords = ({ next, last }: BotRuns, now: number) =>
  [
    next && `Next ${nextAt(next, now)}.`,
    last
      ? `Last ${shortAgo(last.at, now)}: ${checkWords(last.checked) ?? [ENDS[last.status], last.reason].filter(Boolean).join(', ')}`
      : 'Not run yet',
  ]
    .filter(Boolean)
    .join(' ');

/** What a rule costs a week, estimated; undefined before a wake of it was read. */
export const costWords = ({ weeklyCost }: BotRuns) =>
  weeklyCost && weeklyCost.estimatedCostUsd !== null
    ? `${money(weeklyCost.estimatedCostUsd)} a week`
    : undefined;

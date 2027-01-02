import type { BotDetail, BotPreset, BotRuns } from '@mesa/core';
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

/** What a bot does by itself is called. */
export const PRESETS: Record<BotPreset, string> = {
  heartbeat: 'Heartbeat',
  daily: 'Daily check-in',
  weekly: 'Weekly check-in',
  monthly: 'Monthly check-in',
};
export const ruleName = ({ preset, name }: BotDetail['rules'][number]) =>
  preset ? PRESETS[preset] : name;

/** The rules that wake `bot`: without a goal at work, its Heartbeat and check-ins wake nothing. */
export function wakes(bot: BotDetail) {
  const aimed = bot.goals.some(({ state }) => state === 'active');
  return bot.rules.filter((rule) => rule.enabled && (aimed || !rule.preset));
}

/** The run of `bot` that comes first; none while nothing is on a schedule. */
export function nextRun(bot: BotDetail) {
  const [first] = wakes(bot)
    .flatMap((rule) => (rule.next ? [{ at: rule.next, name: ruleName(rule) }] : []))
    .sort((a, b) => Date.parse(a.at) - Date.parse(b.at));
  return first;
}

export const ENDS: Record<NonNullable<BotRuns['last']>['status'], string> = {
  pending: 'waits for your yes',
  queued: 'waits',
  running: 'running',
  done: 'done',
  failed: 'failed',
  cancelled: 'cancelled',
  skipped: 'skipped',
};

/** When a rule runs next, or that its bot is paused, and how its last run went, in one line. */
export const runWords = ({ next, last }: BotRuns, now: number, paused = false) =>
  [
    paused
      ? 'Paused: nothing runs until you resume the bot.'
      : next && `Next ${nextAt(next, now)}.`,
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

import type { BotDetail, BotRuns } from '@mesa/core';
import { money, PRESETS } from '@mesa/core/browser';

/** The intervals of a Heartbeat (rust/mesa-core/src/bots/goals/proactive.rs). */
export const EVERY = [
  ['30m', 'Every 30 minutes'],
  ['1h', 'Every hour'],
  ['2h', 'Every 2 hours'],
  ['4h', 'Every 4 hours'],
] as const;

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

/** What a rule costs a week, estimated; undefined before a wake of it was read. */
export const costWords = ({ weeklyCost }: BotRuns) =>
  weeklyCost && weeklyCost.estimatedCostUsd !== null
    ? `${money(weeklyCost.estimatedCostUsd)} a week`
    : undefined;

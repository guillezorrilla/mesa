import type { BotMilestone } from '@mesa/core';

/** The first number in what a person or a bot wrote: `9` of "9 days", `1200` of "1,200". */
const numberIn = (text: string | undefined) => {
  const found = /-?\d+(\.\d+)?/.exec((text ?? '').replace(/(\d),(?=\d{3})/g, '$1'));
  return found ? Number(found[0]) : undefined;
};

const AT_MOST = /\b(or (less|fewer|under|lower)|at most|under|below|less than|max)\b|[<≤]/i;

/**
 * How near a milestone's latest reading is to its target, 0 to 1, and its readings as numbers for a
 * line. Readings and targets are words: one without a number has no bar. A target that the first
 * reading was above is one to come down to, and its share is how much of the way down is done.
 */
export function progress({ readings, target }: BotMilestone) {
  const counts = readings.map(({ value }) => numberIn(value));
  const goal = numberIn(target);
  const known = counts.filter((count) => count !== undefined);
  const [first] = known;
  const last = counts.at(-1);
  if (goal === undefined || first === undefined || last === undefined)
    return { counts: known, goal, share: undefined };
  const down = AT_MOST.test(target ?? '') || first > goal;
  const share = down
    ? last <= goal
      ? 1
      : first > goal
        ? (first - last) / (first - goal)
        : 0
    : goal > 0
      ? last / goal
      : last >= goal
        ? 1
        : 0;
  return { counts: known, goal, share: Math.min(1, Math.max(0, share)), down };
}

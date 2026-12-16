import { wordSlug } from '@mesa/core/browser';

/** The longest name a bot takes (rust/mesa-core/src/bots/store.rs). */
const MAX = 40;
/** Words that say nothing of what a bot looks after. */
const SMALL = new Set(
  'a an and are at for from in is it its my of on or our that the this to with your'.split(' '),
);

/** What a person typed as the slug a bot is named by. */
export const botName = (typed: string) => wordSlug(typed, MAX);

/** A name from the first words of `goal` that say something, one no bot in `taken` has; its number has room. */
export function nameFromGoal(goal: string, taken: readonly string[]) {
  const words = botName(goal.slice(0, 200))
    .split('-')
    .filter((word) => word && !SMALL.has(word));
  const name =
    words
      .slice(0, 3)
      .join('-')
      .slice(0, MAX - 3)
      .replace(/-$/, '') || 'bot';
  const n = freeNumber(name, taken);
  return n ? `${name}-${n}` : name;
}

/** The first number that makes the slug `name` one no bot in `taken` has; none when it is free. */
function freeNumber(name: string, taken: readonly string[]) {
  if (!taken.includes(name)) return undefined;
  let n = 2;
  while (taken.includes(`${name}-${n}`)) n++;
  return n;
}

/** `title` as a name for a new bot: with a number when a bot in `taken` has it. */
export function freeTitle(title: string, taken: readonly string[]) {
  const n = freeNumber(botName(title), taken);
  return n ? `${title} ${n}` : title;
}

/** A bot's name as a person reads it: `ci-watch` as "Ci watch". */
export const botLabel = (name: string) => {
  const words = name.replaceAll('-', ' ');
  return words.charAt(0).toUpperCase() + words.slice(1);
};

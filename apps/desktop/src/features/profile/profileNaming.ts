import { profileSlug, validProfileName } from '@mesa/core/browser';

/** The name a typed label becomes, and what is wrong with it once something was typed. */
export function newProfileName(label: string, taken: readonly string[]) {
  const name = profileSlug(label);
  const problem = !label.trim()
    ? undefined
    : !validProfileName(name)
      ? 'Use letters or digits.'
      : taken.includes(name)
        ? `A profile named ${name} already exists.`
        : undefined;
  return { name, problem, ready: validProfileName(name) && !problem };
}

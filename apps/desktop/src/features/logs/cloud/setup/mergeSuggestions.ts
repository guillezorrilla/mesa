import type { EnvSuggestion } from '@mesa/core';
import { ENV_WORDS, joinEnvs } from '@mesa/core/browser';
import type { EnvRow } from '../types';

/**
 * The env rows `now` with `suggestions` merged in: the rows already edited stay, one a custom env
 * already holds is left out, and on a `first` setup the guessed names start checked.
 */
export function mergeSuggestions(
  now: readonly EnvRow[],
  suggestions: readonly EnvSuggestion[],
  first: boolean,
): EnvRow[] {
  const custom = now.filter((row) => !row.from);
  const kept = new Map(now.filter((row) => row.from).map((row) => [row.filter, row]));
  const guessed = (name: string) => first && (ENV_WORDS as readonly string[]).includes(name);
  // A kept env that is suggestions joined (joinEnvs) comes back as those rows, checked.
  const saved = new Map<string, string>();
  const left = custom.filter((row) => {
    const parts = suggestions.filter(
      (s) => row.filter === s.filter || row.filter.includes(`(${s.filter})`),
    );
    const whole = joinEnvs(parts.map((s) => ({ name: row.name, filter: s.filter })));
    if (!parts.length || whole[row.name] !== row.filter) return true;
    for (const s of parts) saved.set(s.filter, row.name);
    return false;
  });
  const taken = new Set(left.map((row) => row.filter));
  return [
    ...suggestions
      .filter((s) => !taken.has(s.filter))
      .map((s) => {
        const name = saved.get(s.filter);
        return name
          ? { ...s, name, on: true }
          : (kept.get(s.filter) ?? { ...s, on: guessed(s.name) });
      }),
    ...left,
  ];
}

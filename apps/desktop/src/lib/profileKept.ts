import { useCommand } from './calls/useCommand';
import { readKept, useKept, useKeptLive, writeKept } from './keptValue';

/** `text` as JSON, or undefined when it is missing or does not read. */
const parsed = <T>(text: string | undefined): T | undefined => {
  if (text === undefined) return undefined;
  try {
    return JSON.parse(text) as T;
  } catch {
    return undefined;
  }
};

const useProfileKey = (area: string, name: string) => {
  const profile = useCommand('profile.get').data?.profile;
  return profile && `mesa.${area}.${profile}.${name}`;
};

/**
 * A choice of `area` kept per profile on this machine, across visits and restarts, its setter, and
 * whether the profile is known yet; `fallback` until one is kept, or while the profile still loads.
 */
export function useProfileKept<T>(area: string, name: string, fallback: T) {
  const key = useProfileKey(area, name);
  const [kept, keep] = useKept(key);
  const value = parsed<T>(kept) ?? fallback;
  const set = (next: T | undefined) => keep(next === undefined ? undefined : JSON.stringify(next));
  // Ready once the profile is known: before that nothing kept can be read.
  return [value, set, key !== undefined] as const;
}

/**
 * useProfileKept for what is written from more than one place, or after its screen has gone: every
 * reader shows the last write, and a change starts from what is kept then; undefined forgets it.
 */
export function useProfileKeptLive<T>(area: string, name: string, fallback: T) {
  const key = useProfileKey(area, name);
  const value = parsed<T>(useKeptLive(key)) ?? fallback;
  const change = (next: (last: T) => T | undefined) => {
    if (key === undefined) return;
    const changed = next(parsed<T>(readKept(key)) ?? fallback);
    writeKept(key, changed === undefined ? undefined : JSON.stringify(changed));
  };
  return [value, change] as const;
}

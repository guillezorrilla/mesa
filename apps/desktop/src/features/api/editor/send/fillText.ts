import type { ApiPair } from '@mesa/core/browser';
import { effectiveVariables, needsValue } from '../variables/scope';
import { placeholder } from './sendDetails';

const made: Record<string, () => string> = {
  $timestamp: () => `${Math.floor(Date.now() / 1000)}`,
  $isoTimestamp: () => new Date().toISOString(),
  $guid: () => crypto.randomUUID(),
  $randomUUID: () => crypto.randomUUID(),
};

/** `text` with its variables in place, or nothing while one has no value. */
export function fillText(text: string, variables: ApiPair[]) {
  const known = effectiveVariables(variables);
  let missing = false;
  const filled = text.replace(placeholder, (_, raw: string) => {
    const name = raw.trim();
    const value = known.get(name)?.row.value ?? made[name]?.();
    if (needsValue(value)) missing = true;
    return value ?? '';
  });
  return missing ? undefined : filled;
}

/** Each text of `fields` filled. One that cannot be is left out. */
export const fillAll = <T>(fields: Record<string, T>, variables: ApiPair[]) =>
  Object.fromEntries(
    Object.entries(fields).map(([name, value]) => [
      name,
      typeof value === 'string' ? fillText(value, variables) : value,
    ]),
  );

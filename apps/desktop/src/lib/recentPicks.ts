import { readKept, writeKept } from './keptValue';

const KEPT = 4;
const keyOf = (kind: 'project' | 'model') => `mesa.recent.${kind}`;

/** The values picked last for `kind`, in any of its fields, newest first. */
export const recentPicks = (kind: 'project' | 'model') =>
  readKept(keyOf(kind))?.split('\n').filter(Boolean) ?? [];

/** Puts `value` first among `kind`'s recent picks. */
export const rememberPick = (kind: 'project' | 'model', value: string) =>
  writeKept(
    keyOf(kind),
    [value, ...recentPicks(kind).filter((each) => each !== value)].slice(0, KEPT).join('\n'),
  );

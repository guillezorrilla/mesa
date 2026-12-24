import { useSyncExternalStore } from 'react';
import { readKept, writeKept } from './keptValue';

const KEPT = 4;
/** A Mesa project, a model, a tracker's scope, or what a scope is narrowed to. */
type Kind = 'project' | 'model' | 'scope' | 'inside';
const keyOf = (kind: Kind) => `mesa.recent.${kind}`;

const read = (kind: Kind) => readKept(keyOf(kind));
const picks = (kept: string | undefined) => kept?.split('\n').filter(Boolean) ?? [];
/** The fields on screen, told of a pick made in another. */
const fields = new Set<() => void>();
const subscribe = (changed: () => void) => {
  fields.add(changed);
  return () => fields.delete(changed);
};

/** The values picked last for `kind`, in any of its fields, newest first. */
export const useRecentPicks = (kind: Kind) =>
  picks(useSyncExternalStore(subscribe, () => read(kind)));

/** Puts `value` first among `kind`'s recent picks. */
export const rememberPick = (kind: Kind, value: string) => {
  writeKept(
    keyOf(kind),
    [value, ...picks(read(kind)).filter((each) => each !== value)].slice(0, KEPT).join('\n'),
  );
  for (const changed of fields) changed();
};

import { readKept, useKeptLive, writeKept } from './keptValue';

const KEPT = 4;
/** A Mesa project, a model, a tracker's scope, or what a scope is narrowed to. */
type Kind = 'project' | 'model' | 'scope' | 'inside';
const keyOf = (kind: Kind) => `mesa.recent.${kind}`;

const picks = (kept: string | undefined) => kept?.split('\n').filter(Boolean) ?? [];

/** The values picked last for `kind`, in any of its fields, newest first. */
export const useRecentPicks = (kind: Kind) => picks(useKeptLive(keyOf(kind)));

/** Puts `value` first among `kind`'s recent picks. */
export const rememberPick = (kind: Kind, value: string) =>
  writeKept(
    keyOf(kind),
    [value, ...picks(readKept(keyOf(kind))).filter((each) => each !== value)]
      .slice(0, KEPT)
      .join('\n'),
  );

import type { BotItem } from '@mesa/core';
import { linkName } from '../../../activity/entryWords';
import { nextAt } from '../../../when';

/** What is new of an open finding, in one line: when it is back, its fix, a doubt, or its return. */
export function findingNote(
  {
    fix,
    cameBack,
    unconfirmed,
    snoozedUntil,
  }: Pick<BotItem, 'fix' | 'cameBack' | 'unconfirmed' | 'snoozedUntil'>,
  now: number,
) {
  if (snoozedUntil) return `Back ${nextAt(snoozedUntil, now)}`;
  if (fix?.state === 'merged') return 'Fix merged, waiting for a passing check';
  if (fix?.state === 'open') return `Fix in review: ${linkName(fix.url)}`;
  if (fix) return 'A session is fixing it';
  if (unconfirmed) return `Not seen by the last ${unconfirmed} checks`;
  return cameBack && `Came back: ${cameBack.text}`;
}

import type { BotItem } from '@mesa/core';
import { linkName } from '../../activity/entryWords';

/** What is new of an open finding, in one line: its fix, else that it came back. */
export function findingNote({ fix, cameBack }: Pick<BotItem, 'fix' | 'cameBack'>) {
  if (fix?.state === 'merged') return 'Fix merged, waiting for a passing check';
  if (fix?.state === 'open') return `Fix in review: ${linkName(fix.url)}`;
  if (fix) return 'A session is fixing it';
  return cameBack && `Came back: ${cameBack.text}`;
}

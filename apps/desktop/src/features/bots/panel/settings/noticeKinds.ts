import type { Bot, BotNotice } from '@mesa/core';

/** The kinds of notices a bot sends (rust/mesa-core/src/notifications/muted.rs). */
export const NOTICES: readonly (readonly [kind: BotNotice, label: string, hint: string])[] = [
  ['needs-you', 'Needs you', 'A question, a permission or a choice waits for you.'],
  ['finished', 'Finished', 'It, or a worker of it, is done with a turn.'],
  ['failed', 'Failed', 'A run or a check failed, or a source could not be read.'],
];

/** Which notices `bot` sends, in a few words. */
export const noticesWords = ({ muted, notices }: Pick<Bot, 'muted' | 'notices'>) => {
  if (muted || !notices.length) return 'Muted';
  if (notices.length === NOTICES.length) return 'All on';
  return NOTICES.flatMap(([kind, label]) => (notices.includes(kind) ? [label] : [])).join(', ');
};

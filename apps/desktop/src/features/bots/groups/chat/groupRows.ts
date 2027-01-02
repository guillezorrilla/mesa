import type { GroupDetail, GroupEntry, GroupMessage } from '@mesa/core';
import { telling } from '../../activity/entryWords';

/** A row of a group's chat: what was said, or what happened to an item between. */
export type GroupRow =
  | { kind: 'message'; id: string; message: GroupMessage }
  | { kind: 'entry'; id: string; entry: GroupEntry };

/** How an item can end: its other moves are said by the bot that made them, in a note or a handover. */
const ENDS = ['succeeded', 'failed', 'cancelled'];

/** What was said in a group and what happened to its items, oldest first. */
export function groupRows({ messages, activity }: Pick<GroupDetail, 'messages' | 'activity'>) {
  const rows = [
    ...messages.map((message): GroupRow => ({ kind: 'message', id: `m${message.n}`, message })),
    ...telling(activity, ({ item }) => item.id)
      .filter(({ kind, to }) => kind !== 'state' || ENDS.includes(to ?? ''))
      .map((entry): GroupRow => ({ kind: 'entry', id: entry.id, entry })),
  ];
  const at = (row: GroupRow) => (row.kind === 'message' ? row.message.at : row.entry.at);
  return rows.sort((a, b) => at(a).localeCompare(at(b)));
}

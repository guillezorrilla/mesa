import type { GroupDetail, GroupEntry, GroupMessage } from '@mesa/core';
import { telling } from '../../activity/entryWords';
import { botLabel } from '../../botName';

/** A row of a group's chat: what was said, or what happened to an item between. */
type ToldRow =
  | { kind: 'message'; id: string; message: GroupMessage }
  | { kind: 'entry'; id: string; entry: GroupEntry };
/** Or the bots that gave no answer, one after the other, in one line. */
export type GroupRow = ToldRow | { kind: 'silent'; id: string; text: string };

/** How an item can end: its other moves are said by the bot that made them, in a note or a handover. */
const ENDS = ['succeeded', 'failed', 'cancelled'];

/** Mesa's line for a turn with no answer (rust/mesa-core/src/bots/groups/round.rs, `failed`). */
const SILENT = /^(\S+) did not answer: ([\s\S]*)$/;

/** `rows` with each run of turns that gave no answer as one line, its bots named as everywhere. */
function foldSilent(rows: readonly ToldRow[]) {
  const folded: GroupRow[] = [];
  for (const row of rows) {
    const [, name, why] =
      (row.kind === 'message' && row.message.from === 'mesa' && SILENT.exec(row.message.text)) ||
      [];
    const last = folded.at(-1);
    if (!name || !why) folded.push(row);
    else if (last?.kind === 'silent') last.text += `. ${botLabel(name)}: ${why}`;
    else
      folded.push({ kind: 'silent', id: row.id, text: `${botLabel(name)} did not answer: ${why}` });
  }
  return folded;
}

/** What was said in a group and what happened to its items, oldest first. */
export function groupRows({ messages, activity }: Pick<GroupDetail, 'messages' | 'activity'>) {
  const rows = [
    ...messages.map((message): ToldRow => ({ kind: 'message', id: `m${message.n}`, message })),
    ...telling(activity, ({ item }) => item.id)
      .filter(({ kind, to }) => kind !== 'state' || ENDS.includes(to ?? ''))
      .map((entry): ToldRow => ({ kind: 'entry', id: entry.id, entry })),
  ];
  const at = (row: ToldRow) => (row.kind === 'message' ? row.message.at : row.entry.at);
  return foldSilent(rows.sort((a, b) => at(a).localeCompare(at(b))));
}

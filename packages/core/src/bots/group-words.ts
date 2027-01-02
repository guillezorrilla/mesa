import { botLabel } from '../sessions/record/labels.js';
import type { GroupDetail, GroupEntry, GroupMessage } from './groups.js';
import { telling } from './item-words.js';
import { mentioned } from './mentions.js';

// What a group's chat says, the same on the desktop and the phone: whom a message is for, and the rows
// of what was said. Pure.

export const EVERYONE = 'everyone';

/** Bots by name as words: "Scout, Reef and Gull". */
export const listed = (names: readonly string[]) => {
  const words = names.map((name) => (name === EVERYONE ? 'everyone' : botLabel(name)));
  return words.length < 2
    ? (words[0] ?? '')
    : `${words.slice(0, -1).join(', ')} and ${words.at(-1)}`;
};

/** Whom `text` names of the group: everyone, some of its bots, or nobody. */
export function namedIn(text: string, group: { members: readonly string[] }): string[] {
  const names = [EVERYONE, ...group.members].map((name) => ({ name }));
  const all = mentioned(text, names).map(({ name }) => name);
  return all.includes(EVERYONE) ? [EVERYONE] : all;
}

/** Who of a group works, as "Scout and Reef are working". */
export const workingWords = (names: readonly string[]) =>
  `${listed(names)} ${names.length > 1 ? 'are' : 'is'} working`;

/** Who leads a group of `count` bots; one named for its role needs no more words. */
export const leadWords = (lead: string | null, count: number) => {
  if (!lead) return 'No bots left';
  return lead === 'lead' ? `${count} bots` : `${botLabel(lead)} leads`;
};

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

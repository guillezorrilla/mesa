import type { ChatActivity } from '@mesa/core';
import {
  entryParts,
  type ItemEntry,
  isPlanned,
  linkName,
  type Part,
  telling,
} from '@mesa/core/browser';
import {
  CircleCheck,
  CircleX,
  Link,
  ListPlus,
  type LucideIcon,
  MessageCircleQuestion,
  MessageCircleReply,
  MessageSquare,
  MoveRight,
  Play,
  Send,
} from 'lucide-react';
import { MARKS } from '../panel/item/state/itemState';

export { type ItemEntry, linkName, type Part, telling };

/** One in the bot's chat, with its item. */
export type ChatEntry = Extract<ChatActivity, { item: unknown }>;
/** The header of a rule's run in the bot's chat. */
export type RunHeader = Extract<ChatActivity, { kind: 'run' }>;

/** The mark of where an item went, or of how it ended; one that waits on another is among the planned. */
const mark = (state = ''): { icon: LucideIcon; ink?: string } =>
  MARKS[(state === 'pending' ? 'ready' : state) as keyof typeof MARKS] ?? { icon: MoveRight };

/** The state an entry left its item in, where it says one. */
export const itemStateMark = ({ kind, to }: ItemEntry) =>
  kind === 'added' || kind === 'state' ? mark(to) : kind === 'gate' ? MARKS.blocked : undefined;

const ICONS = {
  added: ListPlus,
  started: Play,
  link: Link,
  question: MessageCircleQuestion,
  answered: MessageCircleReply,
  gate: MessageCircleQuestion,
  comment: MessageSquare,
  handed: Send,
  decided: MessageCircleReply,
};

function entryMark({ kind, to, outcome }: ItemEntry): { icon: LucideIcon; ink?: string } {
  if (kind === 'finished') return { icon: outcome === 'failed' ? CircleX : CircleCheck };
  if (kind !== 'state') return { icon: ICONS[kind] };
  if (isPlanned(to)) return { icon: MoveRight };
  const { icon, ink } = mark(to);
  return { icon, ink };
}

/** An entry as one line, its mark, and the words said with it. */
export const entryWords = (
  entry: ItemEntry,
): { icon: LucideIcon; ink?: string; parts: Part[]; said?: string } => ({
  ...entryMark(entry),
  ...entryParts(entry),
});

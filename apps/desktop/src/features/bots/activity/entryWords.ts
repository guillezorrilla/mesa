import type { ChatActivity, ItemActivity } from '@mesa/core';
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
import { botLabel } from '../botName';
import { MARKS } from '../panel/item/itemState';

/** What happened to an item, as its timeline and its bot's chat have it. */
export type ItemEntry = ItemActivity & { workerName?: string };
/** One in the bot's chat, with its item. */
export type ChatEntry = Extract<ChatActivity, { item: unknown }>;
/** The header of a rule's run in the bot's chat. */
export type RunHeader = Extract<ChatActivity, { kind: 'run' }>;

/** A word of the line, or what it is about: the item, the worker, the link. */
export type Part = string | { of: 'item' | 'worker' | 'link' };

const ITEM = { of: 'item' } as const;
const WORKER = { of: 'worker' } as const;
const LINK = { of: 'link' } as const;

/** The mark of where an item went, or of how it ended; one that waits on another is among the planned. */
const mark = (state = '') =>
  MARKS[(state === 'pending' ? 'ready' : state) as keyof typeof MARKS] ?? {
    label: state,
    icon: MoveRight,
    ink: undefined,
  };

/** The state an entry left its item in, where it says one. */
export const itemStateMark = ({ kind, to }: ItemEntry) =>
  kind === 'added' || kind === 'state' ? mark(to) : kind === 'gate' ? MARKS.blocked : undefined;

/** An entry as one line, its mark, and the words said with it. */
export function entryWords(entry: ItemEntry): {
  icon: LucideIcon;
  ink?: string;
  parts: Part[];
  said?: string;
} {
  const { kind, text: said } = entry;
  switch (kind) {
    case 'added':
      return {
        icon: ListPlus,
        parts:
          entry.to === 'ready' || entry.to === 'pending'
            ? ['Added', ITEM]
            : ['Added', ITEM, `to ${mark(entry.to).label}`],
      };
    case 'state': {
      if (entry.to === 'ready' || entry.to === 'pending')
        return {
          icon: MoveRight,
          parts: [
            ['succeeded', 'failed', 'cancelled'].includes(entry.from ?? '')
              ? 'Reopened'
              : 'Returned',
            ITEM,
          ],
          said,
        };
      const { icon, ink, label } = mark(entry.to);
      return { icon, ink, parts: ['Moved', ITEM, `to ${label}`], said };
    }
    case 'started':
      return { icon: Play, parts: ['Started', WORKER] };
    case 'finished':
      return entry.outcome === 'failed'
        ? { icon: CircleX, parts: [WORKER, 'failed'], said }
        : { icon: CircleCheck, parts: ['Finished', WORKER], said };
    case 'link':
      return { icon: Link, parts: ['Linked', LINK, 'to', ITEM] };
    case 'question':
      return { icon: MessageCircleQuestion, parts: ['Its worker asked about', ITEM], said };
    case 'answered':
      return {
        icon: MessageCircleReply,
        parts: [entry.by === 'person' ? 'You answered about' : 'Answered about', ITEM],
        said,
      };
    case 'gate':
      return { icon: MessageCircleQuestion, parts: ['Asked you about', ITEM], said };
    case 'comment':
      return {
        icon: MessageSquare,
        parts: [entry.by === 'person' ? 'You commented on' : 'Noted on', ITEM],
        said,
      };
    case 'handed':
      return {
        icon: Send,
        parts: [
          entry.by === 'person' ? 'You handed' : 'Handed',
          ITEM,
          `from ${botLabel(entry.fromBot ?? '')} to ${entry.bot ? botLabel(entry.bot) : 'you'}`,
        ],
        said,
      };
    case 'decided':
      return { icon: MessageCircleReply, parts: ['You decided on', ITEM], said: entry.option };
  }
}

/** The entries that say something new: the start of a worker, or its end, says the move it made. */
export function telling<T extends ItemEntry>(entries: readonly T[], itemOf: (entry: T) => string) {
  return entries.filter((entry) => {
    if (entry.kind !== 'state') return true;
    if (
      (entry.from === 'pending' && entry.to === 'ready') ||
      (entry.from === 'ready' && entry.to === 'pending')
    )
      return false;
    const own = entries.filter((other) => itemOf(other) === itemOf(entry));
    const at = own.indexOf(entry);
    const started = entry.to === 'running' && own[at + 1]?.kind === 'started';
    return !started && own[at - 1]?.kind !== 'finished';
  });
}

/** A link in a word or two: `web#1287`, `LC-12`, else its host. */
export function linkName(url: string) {
  const pull = /\/([^/]+)\/(?:pull|pull-requests|issues)\/(\d+)/.exec(url);
  if (pull) return `${pull[1]}#${pull[2]}`;
  const key = /\/(?:browse|issue)\/([A-Z][A-Z0-9]*-\d+)/.exec(url);
  return key?.[1] ?? /^https?:\/\/([^/]+)/.exec(url)?.[1] ?? url;
}

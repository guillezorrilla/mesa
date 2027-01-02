import { botLabel } from '../sessions/record/labels.js';
import type { ItemActivity } from '../tasks/task-file.js';
import type { FindingOutcome } from './items.js';

// What a bot's item says to a person, the same on the desktop and the phone: its state in a word, and
// each thing that happened to it as a line. Each app draws its own marks beside them. Pure.

/** What an item is now, in its person's eyes: its task's state, or what says more than that. */
const LABELS = {
  pending: 'Waits on another',
  ready: 'Planned',
  queued: 'Awaiting delivery',
  running: 'In progress',
  blocked: 'Needs you',
  succeeded: 'Done',
  failed: 'Failed',
  cancelled: 'Cancelled',
  finding: 'Finding',
  /** In progress with a worker at it. */
  'at-work': 'In progress',
  /** The bot goes on with it once what it waits for comes. */
  waiting: 'Waiting',
  recovered: 'Recovered',
  fixed: 'Already fixed',
  'not-valid': 'Discarded: not valid',
  'wont-fix': "Discarded: won't fix",
  duplicate: 'Discarded: duplicate',
} satisfies Record<FindingOutcome, string> & Record<string, string>;
export type ItemStatus = keyof typeof LABELS;

/** A status in words; one this version does not know, as it is. */
export const itemStatusLabel = (status: string) => LABELS[status as ItemStatus] ?? status;

/** What an item is now. */
export function itemStatus(item: {
  state: string;
  group: string;
  needs: readonly unknown[];
  workers: readonly { state: string | null }[];
  outcome?: string;
  waiting?: unknown;
}): ItemStatus {
  if (item.needs.length) return 'blocked';
  if (item.group === 'closed' && item.outcome) return item.outcome as FindingOutcome;
  const working = item.workers.some(({ state }) => state === 'working');
  if (item.waiting && !working) return 'waiting';
  if (item.group === 'findings') return 'finding';
  return item.state === 'running' && working ? 'at-work' : (item.state as ItemStatus);
}

/** What happened to an item, as its timeline and its bot's chat have it. */
export type ItemEntry = ItemActivity & { workerName?: string };

/** A word of the line, or what it is about: the item, the worker, the link. */
export type Part = string | { of: 'item' | 'worker' | 'link' };

const ITEM = { of: 'item' } as const;
const WORKER = { of: 'worker' } as const;
const LINK = { of: 'link' } as const;

/** Whether an item in `state` is among the planned: one that waits on another is too. */
export const isPlanned = (state?: string) => state === 'ready' || state === 'pending';

/** An entry as one line, and the words said with it. */
export function entryParts(entry: ItemEntry): { parts: Part[]; said?: string } {
  const { kind, text: said } = entry;
  const to = itemStatusLabel(entry.to ?? '');
  const mine = entry.by === 'person';
  switch (kind) {
    case 'added':
      return { parts: isPlanned(entry.to) ? ['Added', ITEM] : ['Added', ITEM, `to ${to}`] };
    case 'state':
      if (!isPlanned(entry.to)) return { parts: ['Moved', ITEM, `to ${to}`], said };
      return {
        parts: [
          ['succeeded', 'failed', 'cancelled'].includes(entry.from ?? '') ? 'Reopened' : 'Returned',
          ITEM,
        ],
        said,
      };
    case 'started':
      return { parts: ['Started', WORKER] };
    case 'finished':
      return {
        parts: entry.outcome === 'failed' ? [WORKER, 'failed'] : ['Finished', WORKER],
        said,
      };
    case 'link':
      return { parts: ['Linked', LINK, 'to', ITEM] };
    case 'question':
      return { parts: ['Its worker asked about', ITEM], said };
    case 'answered':
      return { parts: [mine ? 'You answered about' : 'Answered about', ITEM], said };
    case 'gate':
      return { parts: ['Asked you about', ITEM], said };
    case 'comment':
      return { parts: [mine ? 'You commented on' : 'Noted on', ITEM], said };
    case 'handed':
      return {
        parts: [
          mine ? 'You handed' : 'Handed',
          ITEM,
          `from ${botLabel(entry.fromBot ?? '')} to ${entry.bot ? botLabel(entry.bot) : 'you'}`,
        ],
        said,
      };
    case 'decided':
      return { parts: ['You decided on', ITEM], said: entry.option };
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

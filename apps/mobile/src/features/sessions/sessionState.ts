import { BUSY_STATES, type PhoneRow, WAITING_STATES } from '@mesa/core/phone';
import type { StateLook } from '@/components/SessionRow';

// How the phone reads a session state (CONTEXT.md, Session state): its group on the Agents tab,
// its words, and its colour token. The sets are core's, so a new state lands in one place.

export type Group = 'needs-you' | 'working' | 'done';

const has = (set: ReadonlySet<string>, state: string) => set.has(state);

/** Needs you: waiting on a person. Working: at work or queued. Done: the rest. */
export function groupOf(state: string): Group {
  if (has(WAITING_STATES, state)) return 'needs-you';
  if (has(BUSY_STATES, state)) return 'working';
  return 'done';
}

/** Whether a session in this state waits on the person. */
export const needsYou = (state: string) => groupOf(state) === 'needs-you';

export const GROUP_TITLES: Record<Group, string> = {
  'needs-you': 'Needs you',
  working: 'Working',
  done: 'Done',
};

const WORDS: Record<string, string> = {
  working: 'Working',
  'waiting-permission': 'Asks permission',
  'waiting-question': 'Asks a question',
  // Its turn is over: the person reads one word for it, whether the agent still runs or not.
  idle: 'Done',
  done: 'Done',
  failed: 'Failed',
  queued: 'Queued',
  stopped: 'Stopped',
};

/** A state as a person reads it; an unknown one (a newer Mac's) as it is. */
export const stateWords = (state: string) => WORDS[state] ?? state;

/**
 * The state's colour in Mesa's state tokens: an idle one has the done colour, as it reads Done, an
 * unread finished one a brighter green, and a queued one, not started, the working colour hollow.
 */
export function stateColor(state: string, unread = false) {
  const group = groupOf(state);
  if (state === 'queued') return 'border-2 border-state-working';
  if (group === 'needs-you') return 'bg-state-waiting';
  if (group === 'working') return 'bg-state-working';
  if (state === 'failed') return 'bg-state-failed';
  if (unread) return 'bg-state-unread';
  return 'bg-state-done';
}

/**
 * What a listed row says of its state (SessionRow's look). The heading of the group it is under
 * says Working or Done already, so the words are only what that leaves out: what it asks, queued,
 * failed, new, and a coordinator's own state when its crew put it under another heading.
 */
export function rowLook(row: Pick<PhoneRow, 'state' | 'unread'>, under: Group): StateLook {
  const color = stateColor(row.state, row.unread);
  const words = stateWords(row.state);
  if (needsYou(row.state)) return { color, words, tone: 'text-state-waiting' };
  if (row.state === 'failed') return { color, words, tone: 'text-state-failed' };
  if (row.state === 'queued' || row.state === 'stopped') return { color, words };
  if (row.unread && groupOf(row.state) === 'done')
    return { color, words: 'New', tone: 'text-state-done' };
  return groupOf(row.state) === under ? { color } : { color, words };
}

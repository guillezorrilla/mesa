import { MacCallError } from '@mesa/core/phone';
import { heardRecently, offlineText } from '../sessions/offlineText';
import type { MacLink } from './macLink';

/**
 * A call's answer, or why there is none in words; a read that failed keeps the last answer. One
 * kept from before this run of the app says when it was given (`keptAt`).
 */
export type MacRead<T> = { result?: T; error?: string; unanswered?: boolean; keptAt?: number };

/**
 * Runs `run` against the Mac and says why it failed: a Mac that does not answer is offline, as
 * the Agents tab says, and the Mac's own error is its words.
 */
export async function tryCall<T>(
  link: Pick<MacLink, 'lastHeard'>,
  run: () => Promise<T>,
): Promise<MacRead<T>> {
  try {
    return { result: await run() };
  } catch (error) {
    if (!(error instanceof MacCallError) || error.reason === 'failed')
      return { error: (error as Error).message, unanswered: false };
    const heard = await link.lastHeard();
    const now = Date.now();
    return {
      unanswered: error.reason === 'timeout' && heardRecently(heard, now),
      error: offlineText(heard, now),
    };
  }
}

/** `next`, or when it failed, the last answer with `next`'s error: a screen keeps what it showed. */
export const keepLast = async <T extends { error?: string }>(next: T, last?: Promise<T>) =>
  next.error && last ? { ...(await last), ...next } : next;

/** One read at a time, with one more if a change arrived after the Mac took its snapshot. */
export function readQueue<T>() {
  type Read = (last: Promise<T>) => Promise<T>;
  let running = false;
  let queued: Read | undefined;
  const ask = (last: Promise<T>, read: Read) => {
    if (running) {
      queued = read;
      return;
    }
    running = true;
    const next = read(last);
    const finish = () => {
      running = false;
      const again = queued;
      queued = undefined;
      if (again) ask(next, again);
    };
    void next.then(finish, finish);
  };
  return {
    ask,
    clear: () => {
      queued = undefined;
    },
  };
}

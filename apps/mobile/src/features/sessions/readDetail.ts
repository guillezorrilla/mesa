import type { PhoneDetail, PhoneRow } from '@mesa/core/phone';
import type { MacLink } from '../mac/macLink';
import { keepLast, tryCall } from '../mac/tryCall';

export type DetailRead = { detail?: PhoneDetail; row?: PhoneRow; error?: string; keptAt?: number };

const tooLarge = (error?: string) =>
  /^a phone message of \d+ bytes is over 600 KB$/.test(error ?? '');

/** An older Mac includes the output log even with one reply. Fall back to its board
 * without inventing a conversation or marking unseen messages read. */
export async function readDetail(
  link: Pick<MacLink, 'read' | 'lastHeard'>,
  id: string,
  replies: number,
  last?: Promise<DetailRead>,
): Promise<DetailRead> {
  const ask = (count: number) =>
    tryCall(link, () => link.read({ method: 'session', id, replies: count }));
  let next = await ask(replies);
  if (tooLarge(next.error)) {
    const before = await last;
    if (replies > 1) next = await ask(1);
    if (tooLarge(next.error) && before?.detail)
      return {
        ...before,
        error: 'This chat is too large for this Mac version. Showing the last copy.',
      };
    if (tooLarge(next.error)) {
      const board = await tryCall(link, () => link.read({ method: 'sessions' }));
      const row = board.result?.rows.find((entry) => entry.id === id);
      return {
        row: row ?? before?.row,
        error:
          'This Mac version cannot load the full chat. Open it on your Mac to see all replies.',
      };
    }
  }
  return keepLast<DetailRead>(next.error ? { error: next.error } : { detail: next.result }, last);
}

import { REWATCH_MS, SESSION_REPLIES } from '@mesa/core/phone';
import { startTransition, useEffect, useState, useTransition } from 'react';
import { settled } from '@/lib/settled';
import { useOnFocus } from '@/lib/useOnFocus';
import { useRepeatWhileActive } from '@/lib/useRepeatWhileActive';
import { useAskKept } from '../mac/kept/useAskKept';
import { readQueue } from '../mac/tryCall';
import { useMac } from '../mac/useMac';
import { useMacUpdates } from '../mac/useMacUpdates';
import { type DetailRead, readDetail as read } from './readDetail';
import { useSessionWatch } from './useSessionWatch';

/** How often an open session screen asks again when its Mac does not push it (an older Mac). */
const EVERY_MS = 5000;

/** How many of the agent's replies the screen asks for first, and how many more each time. */
const PAGE = 10;

/**
 * One session's detail as a promise to `use()`, as the Mac pushes it while the screen is open
 * (useSessionWatch), read again every minute; from an older Mac, read every 5 s and on its row's
 * update. The session opened last shows its kept detail at once. `again` reads it now, after the
 * phone changed it, `older` asks for more of its replies, and `pushed` says whether the Mac
 * pushes it.
 */
export function useSessionDetail(id: string) {
  const link = useMac();
  useOnFocus(() => link.opened(id));
  const [refresh] = useState(readQueue<DetailRead>);
  useEffect(() => refresh.clear, [refresh]);
  const [count, setCount] = useState(PAGE);
  const [kept] = useState(() => link.kept({ method: 'session', id }));
  const [detail, setDetail] = useState(() =>
    kept ? settled<DetailRead>({ detail: kept.result, keptAt: kept.at }) : read(link, id, PAGE),
  );
  const [loadingOlder, startOlder] = useTransition();
  // The promise is made here, not in an updater: React may run an updater again while it
  // suspends, and each run would ask the Mac again.
  const again = () =>
    refresh.ask(detail, (last) => {
      const next = read(link, id, count, last);
      startTransition(() => setDetail(next));
      return next;
    });
  useAskKept(kept !== undefined, again);
  const older = () => {
    const more = Math.min(count + PAGE, SESSION_REPLIES.most);
    if (more === count || loadingOlder) return;
    const next = read(link, id, more, detail);
    startOlder(() => {
      setCount(more);
      setDetail(next);
    });
  };
  const pushed = useSessionWatch(id, count);
  useRepeatWhileActive(pushed ? REWATCH_MS : EVERY_MS, again);
  useMacUpdates((update) => {
    const watched = update.watched?.find((each) => each.id === id)?.detail;
    if (watched) {
      const next = Promise.resolve({ detail: watched });
      startTransition(() => setDetail(next));
    } else if (!pushed && update.rows.some((row) => row.id === id)) again();
  });
  return {
    read: detail,
    again,
    older,
    loadingOlder,
    atMost: count >= SESSION_REPLIES.most,
    pushed,
  };
}

/** A session screen's reads: the detail to `use()`, reading it again, and paging older replies. */
export type SessionDetail = ReturnType<typeof useSessionDetail>;

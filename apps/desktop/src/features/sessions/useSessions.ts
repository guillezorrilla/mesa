import type { TreeRow } from '@mesa/core';
import { wantsName } from '@mesa/core/browser';
import { useEffect, useMemo, useRef, useState } from 'react';
import { answerWithin } from '@/lib/calls/answerWithin';
import { oneAtATime } from '@/lib/calls/oneAtATime';
import { useCall, useNewFailureAlert } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';

/**
 * How long a look may go unanswered before it is given up, so one call that never answers (a
 * stuck Command server call) cannot hold back every later look and freeze the sidebar (#1431).
 */
export const LOOK_LIMIT_MS = 30_000;

/**
 * Refresh session state when a hook event lands, on the fallback poll (useSessionEvents) and after
 * actions, without overlapping requests, each given up after LOOK_LIMIT_MS. A row the Board is
 * unsure of is placed by the chosen model beside the look, never inside it; the next look shows the reply, so a screen that keeps
 * changing costs at most one ask per look. A session no one has named is named (mesa rename --auto) when it wants one (wantsName): once from its
 * item's title, else once per turn, between turns, until it has one,
 * while `names` (`namesSessions`).
 */
export function useSessions(names = false) {
  const call = useCall();
  const alertNew = useNewFailureAlert('board');
  const [data, setData] = useState<TreeRow[]>();
  // The first look has answered, rows or a failure.
  const [loaded, setLoaded] = useState(false);
  const naming = useRef(names);
  useEffect(() => {
    naming.current = names;
  }, [names]);
  const look = useMemo(() => {
    // Quietly: a model that fails leaves the rules' state, and the row says why.
    const place = oneAtATime(async () => {
      await call('decisions.place');
    });
    return oneAtATime(async () => {
      const result = await answerWithin(call('sessions.list'), LOOK_LIMIT_MS, 'mesa sessions');
      setLoaded(true);
      // Looked at often: a failure alerts once, not on each look.
      alertNew(result.ok ? undefined : result.error);
      if (!result.ok) return;
      const rows = result.data;
      setData(rows);
      if (rows.some((row) => row.managed && row.supervision.pending)) void place();
      // Quietly: core asks each once (nameAsk), and no name yet is tried at the next ask.
      if (naming.current)
        for (const row of rows) if (wantsName(row)) void call('sessions.autoName', { id: row.id });
    });
  }, [call, alertNew]);
  useSessionEvents(look);
  return { data, loaded, look };
}

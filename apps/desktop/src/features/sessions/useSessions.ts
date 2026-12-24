import type { TreeRow } from '@mesa/core';
import { wantsName } from '@mesa/core/browser';
import { useEffect, useMemo, useRef, useState } from 'react';
import { oneAtATime } from '@/lib/calls/oneAtATime';
import { useCall, useLook, useNewFailureAlert } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';

/**
 * Refresh session state when a hook event lands, on the fallback poll (useSessionEvents) and after
 * actions, without overlapping requests (useLook). A row the Board is
 * unsure of is placed by the chosen model beside the look, never inside it; the next look shows the reply, so a screen that keeps
 * changing costs at most one ask per look. A session no one has named is named (mesa rename --auto) when it wants one (wantsName): once from its
 * item's title, else once per turn, between turns, until it has one,
 * while `names` (`namesSessions`).
 */
export function useSessions(names = false) {
  const call = useCall();
  const read = useLook();
  const alertNew = useNewFailureAlert('board');
  const [data, setData] = useState<TreeRow[]>();
  // The first look has answered, rows or a failure.
  const [loaded, setLoaded] = useState(false);
  /** Whether rows show, which one failed look leaves as they are. */
  const shows = useRef(false);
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
      const result = await read('sessions.list');
      setLoaded(true);
      // Looked at often: a failure that goes on alerts once, not on each look.
      alertNew(result.ok ? undefined : result.error, shows.current);
      if (!result.ok) return;
      shows.current = true;
      const rows = result.data;
      setData(rows);
      if (rows.some((row) => row.managed && row.supervision.pending)) void place();
      // Quietly: core asks each once (nameAsk), and no name yet is tried at the next ask.
      if (naming.current)
        for (const row of rows) if (wantsName(row)) void call('sessions.autoName', { id: row.id });
    });
  }, [call, read, alertNew]);
  useSessionEvents(look);
  return { data, loaded, look };
}

import type { TreeRow } from '@mesa/core';
import { type Dispatch, type SetStateAction, useEffect, useEffectEvent, useRef } from 'react';

/**
 * A session new among `active` since the last render opens its project's folded group in the
 * sidebar, so it shows. The first list seen is the baseline: nothing opens on load.
 */
export function useUnfoldOnNewSession(
  active: readonly TreeRow[],
  setClosedProjects: Dispatch<SetStateAction<string[]>>,
) {
  const seen = useRef<ReadonlySet<string>>(undefined);
  const unfold = useEffectEvent((now: ReadonlySet<string>) => {
    const before = seen.current;
    seen.current = now;
    if (!before) return;
    const opened = active.filter((session) => !before.has(session.id));
    if (opened.length)
      setClosedProjects((current) =>
        current.filter((name) => !opened.some((session) => session.project === name)),
      );
  });
  const ids = active.map((session) => session.id).join(' ');
  useEffect(() => unfold(new Set(ids.split(' '))), [ids]);
}

import type { ViewQuery } from '@mesa/core';
import { useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { freeName } from './freeName';

/**
 * What every tracker's Follow dialog does with the view its picker builds (`query`, undefined
 * until complete): Only mine (off at first, so every ticket shows) and Hide done (on at first) on
 * top of it, its name (`typed`, else `base` made free among the profile's views), and Follow,
 * which adds the view, then `onFollowed` with its name. `toggles` are the frame's toggle props.
 */
export function useFollowView(
  onFollowed: (view: string) => void,
  query: ViewQuery | undefined,
  base: string,
  typed = '',
) {
  const run = useRun();
  const { acting, act } = useAct();
  const views = useCommand('tickets.views');
  const [mine, setMine] = useState(false);
  const [hideDone, setHideDone] = useState(true);
  const view = query && {
    ...query,
    ...(mine ? {} : { everyone: true }),
    ...(hideDone ? {} : { showDone: true }),
  };
  const suggested = freeName(
    base,
    (views.data ?? []).map((v) => v.name),
  );
  const name = typed.trim() || suggested;
  const follow = () =>
    void act(async () => {
      const added = view && (await run('tickets.viewsAdd', { view: { ...view, name } }));
      if (added) onFollowed(added.name);
      return undefined;
    });
  return {
    /** The profile's views, once read. */
    views: views.data,
    view,
    name,
    suggested,
    acting,
    follow,
    toggles: { mine, hideDone, onMine: setMine, onHideDone: setHideDone },
  };
}

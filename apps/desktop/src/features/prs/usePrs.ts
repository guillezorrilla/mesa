import type { PrRow } from '@mesa/core';
import { createContext, use, useEffect, useEffectEvent } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useOptional, useRun } from '@/lib/calls/useCommand';
import { useReadAt } from '@/lib/time/useReadAt';
import { useKept } from './useKept';

/** How often the list reads itself again. */
export const PRS_EVERY_MS = 15 * 60_000;
/** How old the list must be before coming back to the window reads it again. */
export const PRS_STALE_MS = 2 * 60_000;
/** How often what is kept is looked at while the list is read, for the projects that are there. */
export const PRS_LANDING_MS = 1000;

/** How many of `prs` are my turn: what the Reviews list, the sidebar and a project's header count. */
export const myTurn = (prs: readonly PrRow[] = []) => prs.filter((pr) => pr.turn === 'you').length;

/**
 * The Reviews list for every project, or `project`'s: read on mount, on refresh, every 15 minutes,
 * and when the window gains focus with a read over 2 minutes old; with when it was last read and
 * how many PRs are my turn. While it is read the last one shows, each project's part as soon as it is
 * new. `readAgain`, the person's Refresh, asks for the rows that show again too.
 */
export function usePrs(args: { project?: string; all?: boolean } = {}) {
  // Optional: before a profile exists there is nothing to list, and that is no failure.
  const list = useOptional('prs', { ...args, done: true });
  const readAt = useReadAt(list.data);
  const { refresh } = list;
  const back = useEffectEvent(() => {
    if (Date.now() - (readAt ?? 0) >= PRS_STALE_MS) void refresh();
  });
  useEffect(() => {
    const timer = setInterval(() => void refresh(), PRS_EVERY_MS);
    window.addEventListener('focus', back);
    return () => {
      clearInterval(timer);
      window.removeEventListener('focus', back);
    };
  }, [refresh]);
  const run = useRun();
  const { act, acting } = useAct();
  const readAgain = () =>
    void act(async () => {
      // With no list yet there is none to change in place.
      if (!list.data) return void (await refresh());
      const data = await run('prs', { ...args, done: true, fresh: true });
      if (data) list.mutate(() => data);
    });
  const busy = list.busy || acting;
  // Everyone's is not kept.
  const kept = useKept(busy && !args.all, 'prs.kept', { project: args.project }, PRS_LANDING_MS);
  // Before the first list is whole there is one to show once it has something.
  const shows = kept && (kept.readAt !== null || kept.prs.length > 0);
  const data = shows ? kept : list.data;
  return {
    list: { ...list, data },
    readAt: readAt ?? (kept?.readAt ? Date.parse(kept.readAt) : undefined),
    toAct: myTurn(data?.prs),
    readAgain,
    busy,
  };
}

export type Prs = ReturnType<typeof usePrs>;

/** The app's one read of every project's list (App): the sidebar, project screens and setup share it. */
export const PrsContext = createContext<Prs | undefined>(undefined);

/** The app's list, when App provides it. */
export const useSharedPrs = () => use(PrsContext);

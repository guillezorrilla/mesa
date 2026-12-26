import type { PrDetail } from '@mesa/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { diffFiles } from '@/features/git/diff/diffFiles';
import { type CommandState, useCommandWhen } from '@/lib/calls/useCommand';
import type { DataOf } from '@/lib/client';

/** Which changes the diff has: what came after my last review, or all of them. */
export type ChangesView = 'since' | 'all';

/**
 * The pull request's changes, all of them or those since my review, `first` until the other is picked,
 * and read again when its head moves. On a next round both are read: the new ones say which files of
 * all of them are marked, and how many there are to pick. `all` is read beside the pull request, which
 * may still be the `kept` one: its head says nothing of what is read now.
 */
export function usePrChanges(
  pr: PrDetail,
  first: ChangesView,
  all: CommandState<DataOf<'prs.diff'>>,
  kept: boolean,
) {
  const { project, number } = pr;
  const [picked, pick] = useState(first);
  const next = pr.reviewed?.moved === true;
  // Picked for one round: the next one starts on all of them again.
  if (!next && !kept && picked === 'since') pick('all');
  const newer = useCommandWhen(next, 'prs.diff', { project, number, since: true });
  const now = kept ? undefined : pr.headSha;
  // What it says is of one head: a push after it is not in its count.
  const [said, say] = useState({ data: newer.data, head: now });
  if (newer.data !== said.data || (!said.head && now)) say({ data: newer.data, head: now });
  // And since one review: an earlier round's answer may still be here.
  const current = said.head === now && newer.data?.since?.commit === pr.reviewed?.commit;
  const read = next && current ? newer.data : undefined;
  // Core gave every change, as it could not tell which are new.
  const untold = read !== undefined && typeof read.since?.commits !== 'number';
  const view = next && !untold ? picked : 'all';
  // A push while it is open: the threads' new lines are of the new diff.
  const head = useRef(now);
  const moved = useEffectEvent(() => {
    void all.refresh();
    if (next) void newer.refresh();
  });
  useEffect(() => {
    if (!now || head.current === now) return;
    const first = !head.current;
    head.current = now;
    if (!first) moved();
  }, [now]);
  return {
    diff: view === 'since' ? newer : all,
    view,
    /** Shows the others; none when there is no choice. */
    pick: next && !untold ? pick : undefined,
    /** What the last review is compared with; none on a first one, or until it is read. */
    since: read?.since,
    /** The paths of the files that changed since my review; none until they are read, or not known. */
    fresh: read && !untold ? new Set(diffFiles(read.rows).map(({ path }) => path)) : undefined,
    /** They could not be read. */
    failed: next && Boolean(newer.error),
  };
}

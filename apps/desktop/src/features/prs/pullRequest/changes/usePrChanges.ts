import type { PrDetail } from '@mesa/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { diffFiles } from '@/features/git/diff/diffFiles';
import { useCommand } from '@/lib/calls/useCommand';

/** Which changes the diff has: what came after my last review, or all of them. */
export type ChangesView = 'since' | 'all';

/**
 * The pull request's changes, all of them or those since my review, `first` until the other is picked,
 * and read again when its head moves. On a next round both are read: the new ones say which files of
 * all of them are marked, and how many there are to pick.
 */
export function usePrChanges(pr: PrDetail, first: ChangesView) {
  const { project, number } = pr;
  const [picked, pick] = useState(first);
  const next = pr.reviewed?.moved === true;
  // Picked for one round: the next one starts on all of them again.
  if (!next && picked === 'since') pick('all');
  const all = useCommand('prs.diff', { project, number });
  // On a first round this is the same read, which goes out once.
  const newer = useCommand('prs.diff', { project, number, ...(next ? { since: true } : {}) });
  // What it says is of one head: a push after it is not in its count.
  const [kept, keep] = useState({ data: newer.data, head: pr.headSha });
  if (newer.data !== kept.data) keep({ data: newer.data, head: pr.headSha });
  // And since one review: an earlier round's answer may still be here.
  const current = kept.head === pr.headSha && newer.data?.since?.commit === pr.reviewed?.commit;
  const read = next && current ? newer.data : undefined;
  // Core gave every change, as it could not tell which are new.
  const untold = read !== undefined && typeof read.since?.commits !== 'number';
  const view = next && !untold ? picked : 'all';
  // A push while it is open: the threads' new lines are of the new diff.
  const head = useRef(pr.headSha);
  const moved = useEffectEvent(() => {
    void all.refresh();
    if (next) void newer.refresh();
  });
  useEffect(() => {
    if (head.current === pr.headSha) return;
    head.current = pr.headSha;
    moved();
  }, [pr.headSha]);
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

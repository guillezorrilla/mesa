import type { PrDetail } from '@mesa/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useCommand } from '@/lib/calls/useCommand';

/** Which changes the diff has: what came after my last review, or all of them. */
export type ChangesView = 'since' | 'all';

/**
 * The pull request's changes, read again when its head moves: on a next round only those since my
 * review, until all are asked for.
 */
export function usePrChanges(pr: PrDetail) {
  const [picked, pick] = useState<ChangesView>('since');
  const next = pr.reviewed?.moved === true;
  const asked = next ? picked : 'all';
  const diff = useCommand('prs.diff', {
    project: pr.project,
    number: pr.number,
    ...(asked === 'since' ? { since: true } : {}),
  });
  // Kept while all of them show, as the line over the diff still says it.
  // What it says is of one head: a push after it is not in its count.
  const [kept, keep] = useState({ said: diff.data?.since, head: pr.headSha });
  if (asked === 'since' && diff.data?.since && diff.data.since !== kept.said)
    keep({ said: diff.data.since, head: pr.headSha });
  const since = kept.head === pr.headSha ? kept.said : undefined;
  // Core gave every change, as it could not tell which are new.
  const untold = since?.commits === null;
  // A push while it is open: the threads' new lines are of the new diff.
  const head = useRef(pr.headSha);
  const moved = useEffectEvent(() => void diff.refresh());
  useEffect(() => {
    if (head.current === pr.headSha) return;
    head.current = pr.headSha;
    moved();
  }, [pr.headSha]);
  return {
    diff,
    view: untold ? 'all' : asked,
    /** Shows the others; none when there is no choice. */
    pick: next && !untold ? pick : undefined,
    /** What the last review is compared with; none on a first one. */
    since: next ? since : undefined,
  };
}

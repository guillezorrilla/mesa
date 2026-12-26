import type { PrDetail } from '@mesa/core';
import { type RefObject, useState } from 'react';
import { type DiffFile, diffFiles } from '@/features/git/diff/diffFiles';
import { useDiffStack } from '@/features/git/diff/stack/useDiffStack';
import type { PrLanding } from '@/lib/window/workspaceView';
import { usePrChanges } from '../changes/usePrChanges';
import { type Finding, threadOf, undecided } from '../drafts';
import type { SideTab } from '../side/SideColumn';
import { diffOrder, isInSince, type Place } from '../threads/threadPlace';
import { usePrThreads } from '../threads/usePrThreads';
import { useGoTo } from './useGoTo';
import { useLanding } from './useLanding';
import { usePrColumns } from './usePrColumns';

/** Where in the review itself to land. */
export type ReviewLanding = Exclude<PrLanding, 'finish'>;

/**
 * Where the reader is in a pull request: its diff and threads, the file open whole, the columns
 * around them, and the ways to go from one place to another. `row` is the element the columns share.
 */
export function usePrReview(
  pr: PrDetail,
  /** Where to land: in the changes once they are read. */
  at: ReviewLanding | undefined,
  row: RefObject<HTMLElement | null>,
  search: RefObject<HTMLInputElement | null>,
  /** All its changes, and whether `pr` is the kept page still. */
  all: Parameters<typeof usePrChanges>[2],
  kept: boolean,
) {
  const columns = usePrColumns(row, at === 'checks');
  const [tab, setTab] = useState<SideTab>(at === 'checks' ? 'checks' : 'comments');
  const [whole, setWhole] = useState<DiffFile>();
  const showTab = (to: SideTab) => {
    setTab(to);
    columns.showSide(true);
  };
  const changes = usePrChanges(pr, at === 'changed' ? 'since' : 'all', all, kept);
  const { diff, view } = changes;
  // Viewed on its own in each: the same file is another change in the other.
  const place = `pr:${pr.project}:${pr.number}${view === 'since' ? ':since' : ''}`;
  const stack = useDiffStack(diffFiles(diff.data?.rows ?? []), place);
  const threads = usePrThreads(pr, stack, view, () => showTab('comments'));
  const inDiff = (path: string | null) => stack.files.some((file) => file.path === path);
  const isRead = Boolean(diff.data ?? diff.error);
  const { hasGone, uncover, step, showView, goToThread, goToPlace } = useGoTo({
    changes,
    isRead,
    stack,
    threads,
    columns,
    search,
    onCloseWhole: () => setWhole(undefined),
  });
  const findings = diffOrder(undecided(pr), stack.files);
  /** To a finding: in its thread when it answers one, else on its line. */
  const goToFinding = (finding: Finding) => {
    const thread = threadOf(pr, finding);
    if (thread) goToThread(thread);
    else goToPlace(finding);
  };
  const [answer] = threads.answers;
  const [finding] = findings;
  const answers = answer && (() => goToThread(answer));
  const decide = finding && (() => goToFinding(finding));
  const ways: Partial<Record<ReviewLanding, (() => void) | undefined>> = { answers, decide };
  useLanding(at && ways[at], isRead, hasGone);
  const [unseen] = threads.unseen;
  return {
    columns,
    tab,
    setTab,
    /** Brings the column beside the diff on its checks. */
    showChecks: () => showTab('checks'),
    diff,
    view,
    /** Shows the changes since my review or all of them; none when there is no choice. */
    showView: changes.pick && showView,
    since: changes.since,
    /** The files that are new since my review; none when that is not known. */
    fresh: changes.fresh,
    /** What is new could not be read. */
    freshFailed: changes.failed,
    stack,
    threads,
    inDiff,
    /** Whether the diff has a place for a comment there: its line or, in all the changes, its file. */
    shows: (place: Place) =>
      view === 'since' ? isInSince(place, stack.files) : inDiff(place.path),
    step,
    /** To the next thread with a new answer, and which of them it is; none once each was gone to. */
    nextAnswer: unseen && {
      go: () => goToThread(unseen),
      at: threads.answers.indexOf(unseen) + 1,
      of: threads.answers.length,
    },
    /** What I have not decided on, in the diff's order. */
    findings,
    goToFinding,
    /** To the first of them; none without one. */
    decide,
    /** The file shown whole, and the one being read. */
    whole,
    setWhole,
    current: whole ?? stack.current,
    showFile: (key: string) => {
      uncover();
      stack.show(key);
    },
    goToThread,
    goToPlace,
    /** Whether a draft has a line, or a file's top, to go to. */
    canGoTo: (draft: Place) => draft.path !== null && (view === 'since' || inDiff(draft.path)),
  };
}

export type PrReviewState = ReturnType<typeof usePrReview>;

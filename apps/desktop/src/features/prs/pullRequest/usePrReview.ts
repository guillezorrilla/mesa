import type { PrDetail } from '@mesa/core';
import { type RefObject, useEffect, useEffectEvent, useRef, useState } from 'react';
import { type DiffFile, diffFiles } from '@/features/git/diff/diffFiles';
import { useDiffStack } from '@/features/git/diff/stack/useDiffStack';
import { useScreenKeys } from '@/lib/keyboard/useScreenKeys';
import type { PrLanding } from '@/lib/window/workspaceView';
import { type ChangesView, usePrChanges } from './changes/usePrChanges';
import { type Finding, undecided } from './drafts';
import type { SideTab } from './side/SideColumn';
import { diffOrder, isInSince, type Place, type Thread } from './threads/threadPlace';
import { usePrThreads } from './threads/usePrThreads';
import { usePrColumns } from './usePrColumns';

/** Where in the review itself to land. */
export type ReviewLanding = Exclude<PrLanding, 'finish'>;
/** A thread, or the place of a draft, a finding or an answer, to go to. */
type Next = { thread: Thread } | { place: Place & { id?: string } };

/**
 * Where the reader is in a pull request: its diff and threads, the file open whole, the columns
 * around them, and the ways to go from one place to another. `row` is the element the columns share.
 */
export function usePrReview(
  pr: PrDetail,
  /** Where to land, once the changes are read. */
  at: ReviewLanding | undefined,
  row: RefObject<HTMLElement | null>,
  search: RefObject<HTMLInputElement | null>,
) {
  const columns = usePrColumns(row);
  const [tab, setTab] = useState<SideTab>('comments');
  const [whole, setWhole] = useState<DiffFile>();
  const changes = usePrChanges(pr);
  const { diff, view } = changes;
  // Viewed on its own in each: the same file is another change in the other.
  const place = `pr:${pr.project}:${pr.number}${view === 'since' ? ':since' : ''}`;
  const stack = useDiffStack(diffFiles(diff.data?.rows ?? []), place);
  const threads = usePrThreads(pr, stack, view, () => {
    setTab('comments');
    columns.showSide(true);
  });
  const inDiff = (path: string | null) => stack.files.some((file) => file.path === path);
  // Whether the reader is somewhere already, by the landing or on their own.
  const landed = useRef(false);
  // Where to go once the changes are read: they still are, or all of them are for a comment the
  // shorter diff does not have.
  const [next, setNext] = useState<Next>();
  /** Before going to a place in the diff: nothing stays over it. */
  const uncover = () => {
    landed.current = true;
    setNext(undefined);
    setWhole(undefined);
    if (columns.sideOver) columns.showSide(false);
  };
  const step = (by: 1 | -1) => {
    uncover();
    threads.step(by);
  };
  const showView = (to: ChangesView) => {
    uncover();
    changes.pick?.(to);
  };
  const isRead = Boolean(diff.data ?? diff.error);
  /** Whether `to` waits for changes to be read: the shorter ones, or all when those do not have it. */
  const waits = (to: Next, place: Place) => {
    if (view === 'all' || (isRead && isInSince(place, stack.files))) return false;
    if (isRead) showView('all');
    else uncover();
    setNext(to);
    return true;
  };
  const goToThread = (thread: Thread) => {
    if (waits({ thread }, thread)) return;
    if (inDiff(thread.path)) uncover();
    threads.go(thread);
  };
  const goToPlace = (place: Place & { id?: string }) => {
    if (waits({ place }, place)) return;
    uncover();
    threads.goTo(place);
  };
  const arrive = useEffectEvent(() => {
    if (!next) return;
    // First, as going there may set where to go next.
    setNext(undefined);
    if ('thread' in next) goToThread(next.thread);
    else goToPlace(next.place);
  });
  useEffect(() => {
    if (!next || !isRead) return;
    const frame = requestAnimationFrame(() => arrive());
    return () => cancelAnimationFrame(frame);
  }, [next, isRead]);
  const answers = () => {
    const [first] = threads.answers;
    if (first) goToThread(first);
  };
  const findings = diffOrder(undecided(pr), stack.files);
  /** To a finding: in its thread when it answers one, else on its line. */
  const goToFinding = (finding: Finding) => {
    const thread = pr.threads.find(({ id }) => id === finding.replyTo);
    if (thread) goToThread(thread);
    else goToPlace(finding);
  };
  const decide = () => {
    const [first] = findings;
    if (first) goToFinding(first);
  };
  useScreenKeys({
    n: () => step(1),
    p: () => step(-1),
    t: () => {
      columns.showFiles(true);
      // Once the column is there.
      requestAnimationFrame(() => search.current?.focus());
    },
  });
  // The opener's place, once: where the changes stop being read, whether they came or not, and an
  // answer or a finding is there, as the copy kept from an earlier visit may not have it yet.
  const there = at === 'decide' ? findings.length : at === 'answers' ? threads.answers.length : 0;
  const ready = there > 0 && isRead;
  const land = useEffectEvent(() => {
    if (landed.current) return;
    if (at === 'decide') decide();
    else answers();
  });
  useEffect(() => {
    if (!ready) return;
    const frame = requestAnimationFrame(() => land());
    return () => cancelAnimationFrame(frame);
  }, [ready]);
  return {
    columns,
    tab,
    setTab,
    diff,
    view,
    /** Shows the changes since my review or all of them; none when there is no choice. */
    showView: changes.pick && showView,
    since: changes.since,
    stack,
    threads,
    inDiff,
    /** Whether the diff has a place for a comment there: its line or, in all the changes, its file. */
    shows: (place: Place) =>
      view === 'since' ? isInSince(place, stack.files) : inDiff(place.path),
    step,
    /** To the first thread with a new answer; none without one. */
    answers: threads.answers.length ? answers : undefined,
    /** What I have not decided on, in the diff's order. */
    findings,
    goToFinding,
    /** To the first of them; none without one. */
    decide: findings.length ? decide : undefined,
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

import type { PrDetail } from '@mesa/core';
import { type RefObject, useEffect, useEffectEvent, useRef, useState } from 'react';
import { type DiffFile, diffFiles } from '@/features/git/diff/diffFiles';
import { useDiffStack } from '@/features/git/diff/stack/useDiffStack';
import { useCommand } from '@/lib/calls/useCommand';
import { useScreenKeys } from '@/lib/keyboard/useScreenKeys';
import type { SideTab } from './side/SideColumn';
import type { Place, Thread } from './threads/threadPlace';
import { usePrThreads } from './threads/usePrThreads';
import { usePrColumns } from './usePrColumns';

/**
 * Where the reader is in a pull request: its diff and threads, the file open whole, the columns
 * around them, and the ways to go from one place to another. `row` is the element the columns share.
 */
export function usePrReview(
  pr: PrDetail,
  /** Where to land, once the changes are read. */
  at: 'answers' | undefined,
  row: RefObject<HTMLElement | null>,
  search: RefObject<HTMLInputElement | null>,
) {
  const columns = usePrColumns(row);
  const [tab, setTab] = useState<SideTab>('comments');
  const [whole, setWhole] = useState<DiffFile>();
  const diff = useCommand('prs.diff', { project: pr.project, number: pr.number });
  const stack = useDiffStack(diffFiles(diff.data?.rows ?? []), `pr:${pr.project}:${pr.number}`);
  const threads = usePrThreads(pr, stack, () => {
    setTab('comments');
    columns.showSide(true);
  });
  const inDiff = (path: string | null) => stack.files.some((file) => file.path === path);
  // Whether the reader is somewhere already, by the landing or on their own.
  const landed = useRef(false);
  /** Before going to a place in the diff: nothing stays over it. */
  const uncover = () => {
    landed.current = true;
    setWhole(undefined);
    if (columns.sideOver) columns.showSide(false);
  };
  const step = (by: 1 | -1) => {
    uncover();
    threads.step(by);
  };
  const answers = () => {
    const [first] = threads.answers;
    if (!first) return;
    uncover();
    threads.go(first);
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
  // answer is there, as the copy kept from an earlier visit may not have it yet.
  const ready = at === 'answers' && threads.answers.length > 0 && Boolean(diff.data ?? diff.error);
  const land = useEffectEvent(() => !landed.current && answers());
  useEffect(() => {
    if (!ready) return;
    const frame = requestAnimationFrame(() => land());
    return () => cancelAnimationFrame(frame);
  }, [ready]);
  // A push while it is open: the threads' new lines are of the new diff.
  const head = useRef(pr.headSha);
  const moved = useEffectEvent(() => void diff.refresh());
  useEffect(() => {
    if (head.current === pr.headSha) return;
    head.current = pr.headSha;
    moved();
  }, [pr.headSha]);
  return {
    columns,
    tab,
    setTab,
    diff,
    stack,
    threads,
    inDiff,
    step,
    /** To the first thread with a new answer; none without one. */
    answers: threads.answers.length ? answers : undefined,
    /** The file shown whole, and the one being read. */
    whole,
    setWhole,
    current: whole ?? stack.current,
    showFile: (key: string) => {
      uncover();
      stack.show(key);
    },
    goToThread: (thread: Thread) => {
      if (inDiff(thread.path)) uncover();
      threads.go(thread);
    },
    goToPlace: (place: Place) => {
      uncover();
      threads.goTo(place);
    },
  };
}

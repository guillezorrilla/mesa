import { type RefObject, useEffect, useEffectEvent, useRef, useState } from 'react';
import type { DiffStackState } from '@/features/git/diff/stack/useDiffStack';
import { useScreenKeys } from '@/lib/keyboard/useScreenKeys';
import type { ChangesView, usePrChanges } from '../changes/usePrChanges';
import { isInSince, type Place, type Thread } from '../threads/threadPlace';
import type { PrThreads } from '../threads/usePrThreads';
import type { usePrColumns } from './usePrColumns';

/** A thread, or the place of a draft, a finding or an answer, to go to. */
type Next = { thread: Thread } | { place: Place & { id?: string } };

/**
 * The ways to go to a place in the diff, by a click or a key; one gone to while the changes are
 * read waits for them.
 */
export function useGoTo(props: {
  changes: ReturnType<typeof usePrChanges>;
  /** The changes were read, or could not be. */
  isRead: boolean;
  stack: DiffStackState;
  threads: PrThreads;
  columns: ReturnType<typeof usePrColumns>;
  search: RefObject<HTMLInputElement | null>;
  /** Closes the file open whole over the diff. */
  onCloseWhole: () => void;
}) {
  const { changes, isRead, stack, threads, columns, search } = props;
  // Whether the reader is somewhere already, by the landing or on their own.
  const gone = useRef(false);
  // Where to go once the changes are read: they still are, or all of them are for a comment the
  // shorter diff does not have.
  const [next, setNext] = useState<Next>();
  /** Before going to a place in the diff: nothing stays over it. */
  const uncover = () => {
    gone.current = true;
    setNext(undefined);
    props.onCloseWhole();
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
  /** Whether `to` waits for changes to be read: the shorter ones, or all when those do not have it. */
  const waits = (to: Next, place: Place) => {
    if (changes.view === 'all' || (isRead && isInSince(place, stack.files))) return false;
    if (isRead) showView('all');
    else uncover();
    setNext(to);
    return true;
  };
  const goToThread = (thread: Thread) => {
    if (waits({ thread }, thread)) return;
    if (stack.files.some(({ path }) => path === thread.path)) uncover();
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
  useScreenKeys({
    n: () => step(1),
    p: () => step(-1),
    t: () => {
      columns.showFiles(true);
      // Once the column is there.
      requestAnimationFrame(() => search.current?.focus());
    },
  });
  return { hasGone: () => gone.current, uncover, step, showView, goToThread, goToPlace };
}

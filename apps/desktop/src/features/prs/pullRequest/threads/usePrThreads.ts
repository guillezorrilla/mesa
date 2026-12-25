import type { PrDetail } from '@mesa/core';
import { useState } from 'react';
import type { DiffStackState } from '@/features/git/diff/stack/useDiffStack';
import type { ChangesView } from '../changes/usePrChanges';
import { threadOf, undecided } from '../drafts';
import { diffOrder, isInSince, lineIn, type Place, type Thread } from './threadPlace';

/**
 * The pull request's threads in the order the diff shows them: which are open (the resolved and
 * outdated start folded), the one last gone to (a finding too), and the ways to go to one.
 */
export function usePrThreads(
  pr: Pick<PrDetail, 'threads' | 'drafts' | 'heldBack' | 'headSha'>,
  stack: DiffStackState,
  view: ChangesView,
  /** Told of a place gone to that is on no file of the diff. */
  onElsewhere: () => void,
) {
  const [selected, setSelected] = useState<string>();
  // Folded or opened by hand, against how it starts.
  const [byHand, setByHand] = useState<Readonly<Record<string, boolean>>>({});
  const all = diffOrder(pr.threads, stack.files);
  const shows = (place: Place) => view === 'all' || isInSince(place, stack.files);
  // A finding that answers a thread is in its card.
  const findings = undecided(pr).filter((finding) => !threadOf(pr, finding));
  const stops = diffOrder([...pr.threads, ...findings], stack.files).filter(shows);
  const index = stops.findIndex(({ id }) => id === selected);
  const setOpen = (id: string, open: boolean) => setByHand((last) => ({ ...last, [id]: open }));
  const answers = all.filter((thread) => thread.answered);
  /** Shows a comment's line, or its file's top when the diff has no such line. */
  const goTo = (place: Place & { id?: string }) => {
    setSelected(place.id);
    const file = stack.files.find(({ path }) => path === place.path);
    if (!file) return onElsewhere();
    if (stack.folded(file)) stack.toggleFold(file);
    stack.show(file.key, lineIn(place, file.rows));
  };
  const go = (thread: Thread) => {
    setOpen(thread.id, true);
    goTo(thread);
  };
  return {
    all,
    /** All but the ones the diff since my review does not have. */
    shown: all.filter(shows),
    /** What to step through: those, and the findings to decide on. */
    stops,
    /** The threads of mine answered since my last word. */
    answers,
    selected,
    /** The place of the selected one among the stops; -1 with none. */
    index,
    /** `mine`: I am writing in it, or have a draft there, so it starts open whatever its state. */
    isOpen: (thread: Thread, mine: boolean) =>
      byHand[thread.id] ?? (mine || !(thread.resolved || thread.outdated)),
    setOpen,
    /** How a thread starts again, once it is resolved or opened again. */
    settle: (id: string) =>
      setByHand((last) => {
        const next = { ...last };
        delete next[id];
        return next;
      }),
    goTo,
    go,
    /** To the next or previous stop, round from the last to the first. */
    step: (by: 1 | -1) => {
      const from = index < 0 && by < 0 ? 0 : index;
      const next = stops.at((from + by) % stops.length);
      if (next && 'comments' in next) go(next);
      else if (next) goTo(next);
    },
  };
}

export type PrThreads = ReturnType<typeof usePrThreads>;

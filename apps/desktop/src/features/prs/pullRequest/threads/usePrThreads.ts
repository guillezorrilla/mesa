import type { PrDetail } from '@mesa/core';
import { useState } from 'react';
import type { DiffStackState } from '@/features/git/diff/stack/useDiffStack';
import type { ChangesView } from '../changes/usePrChanges';
import { isInSince, lineIn, type Place, type Thread, threadOrder } from './threadPlace';

/**
 * The pull request's threads in the order the diff shows them: which are open (the resolved and
 * outdated start folded), the one last gone to, and the ways to go to one.
 */
export function usePrThreads(
  pr: Pick<PrDetail, 'threads'>,
  stack: DiffStackState,
  view: ChangesView,
  /** Told of a thread gone to that is on no file of the diff. */
  onElsewhere: () => void,
) {
  const [selected, setSelected] = useState<string>();
  // Folded or opened by hand, against how it starts.
  const [byHand, setByHand] = useState<Readonly<Record<string, boolean>>>({});
  const all = threadOrder(pr.threads, stack.files);
  const shown = view === 'all' ? all : all.filter((thread) => isInSince(thread, stack.files));
  const index = shown.findIndex(({ id }) => id === selected);
  const setOpen = (id: string, open: boolean) => setByHand((last) => ({ ...last, [id]: open }));
  const answers = all.filter((thread) => thread.answered);
  /** Shows a comment's line, or its file's top when the diff has no such line; false with neither. */
  const goTo = (place: Place) => {
    const file = stack.files.find(({ path }) => path === place.path);
    if (!file) return false;
    if (stack.folded(file)) stack.toggleFold(file);
    stack.show(file.key, lineIn(place, file.rows));
    return true;
  };
  const go = (thread: Thread) => {
    setSelected(thread.id);
    setOpen(thread.id, true);
    // An outdated one is above its file's lines, whatever line it names.
    if (!goTo(thread.outdated ? { ...thread, line: null } : thread)) onElsewhere();
  };
  return {
    all,
    /** Those to step through: all but the ones the diff since my review does not have. */
    shown,
    /** The threads of mine answered since my last word. */
    answers,
    selected,
    /** The place of the selected one among those shown; -1 with none. */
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
    /** To the next or previous thread, round from the last to the first. */
    step: (by: 1 | -1) => {
      const from = index < 0 && by < 0 ? 0 : index;
      const next = shown.at((from + by) % shown.length);
      if (next) go(next);
    },
  };
}

export type PrThreads = ReturnType<typeof usePrThreads>;

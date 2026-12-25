import type { PrDetail } from '@mesa/core';
import { useState } from 'react';
import type { DiffStackState } from '@/features/git/diff/stack/useDiffStack';
import type { ChangesView } from '../changes/usePrChanges';
import { myDrafts, threadOf, undecided } from '../drafts';
import { diffOrder, isInSince, lineIn, type Place, type Thread } from './threadPlace';

const seenKey = ({ id, comments }: Thread) => `${id} ${comments.length}`;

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
  // With its place among the stops, as a finding discarded is no stop any more.
  const [last, setLast] = useState<{ id?: string; index: number }>({ index: -1 });
  const selected = last.id;
  // Folded or opened by hand, against how it starts.
  const [byHand, setByHand] = useState<Readonly<Record<string, boolean>>>({});
  // The answers gone to, each by how many there were: another one makes it new again.
  const [seen, setSeen] = useState<readonly string[]>([]);
  const all = diffOrder(pr.threads, stack.files);
  const shows = (place: Place) => view === 'all' || isInSince(place, stack.files);
  // One that answers a thread is in its card, and my draft on no file is the review's own words.
  const alone = [...undecided(pr), ...myDrafts(pr).filter(({ path }) => path !== null)].filter(
    (draft) => !threadOf(pr, draft),
  );
  const stops = diffOrder([...pr.threads, ...alone], stack.files).filter(shows);
  const index = stops.findIndex(({ id }) => id === selected);
  const setOpen = (id: string, open: boolean) => setByHand((last) => ({ ...last, [id]: open }));
  const answers = all.filter((thread) => thread.answered);
  const unseen = answers.filter((thread) => !seen.includes(seenKey(thread)));
  /** Shows a comment's line, or its file's top when the diff has no such line. */
  const goTo = (place: Place & { id?: string }) => {
    setLast({ id: place.id, index: stops.findIndex(({ id }) => id === place.id) });
    const file = stack.files.find(({ path }) => path === place.path);
    if (!file) return onElsewhere();
    if (stack.folded(file)) stack.toggleFold(file);
    stack.show(file.key, lineIn(place, file.rows));
  };
  const go = (thread: Thread) => {
    setOpen(thread.id, true);
    if (unseen.includes(thread)) setSeen((last) => [...last, seenKey(thread)]);
    goTo(thread);
  };
  return {
    all,
    /** All but the ones the diff since my review does not have. */
    shown: all.filter(shows),
    /** What to step through: those, the findings to decide on, and my drafts. */
    stops,
    /** The threads of mine answered since my last word. */
    answers,
    /** Those of them not gone to yet. */
    unseen,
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
      // The last one gone to is no stop any more: the one after it is in its place now.
      const gone = Math.max(last.index, 0) - (by > 0 ? 1 : 0);
      const from = index < 0 ? gone : index;
      const next = stops.at((from + by) % stops.length);
      if (next && 'comments' in next) go(next);
      else if (next) goTo(next);
    },
  };
}

export type PrThreads = ReturnType<typeof usePrThreads>;

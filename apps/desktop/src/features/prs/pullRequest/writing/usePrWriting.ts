import { useEffect, useState } from 'react';
import type { LineSpan } from '@/features/git/diff/notes/useLinePick';
import type { PrRef } from '@/lib/client/projects/prs';
import { useProfileKeptLive } from '@/lib/profileKept';
import { prKey } from '../../prKey';

/**
 * A comment being written on lines of a file, named by the line it was begun on; `head` is the
 * pull request's head those lines are of.
 */
export type LineComment = LineSpan & {
  id: string;
  path: string;
  head?: string;
  /** Its words are a question to the agent, not a comment. */
  ask?: boolean;
  /** The words it was begun with. */
  initial?: string;
  /** Not shown until a comment is begun on its line again. */
  away?: boolean;
};
/** The fields that are open: comments on lines, the last one begun last, and answers and edits by id. */
type Open = { comments: LineComment[]; others: string[] };

const NONE: Open = { comments: [], others: [] };

/** An answer in a thread, an edit of a draft, and a follow-up to an agent's answer, as the fields' ids. */
export const replyId = (thread: string) => `reply:${thread}`;
export const editId = (draft: string) => `edit:${draft}`;
export const followId = (answer: string) => `follow:${answer}`;

/**
 * What the person is writing on the pull request: which fields are open and where, kept on this
 * machine until each is saved or cancelled. A field's words are its own (WritingField).
 */
export function usePrWriting(pr: PrRef & { headSha?: string }) {
  const [open, change] = useProfileKeptLive<Open>('pr-writing', prKey(pr), NONE);
  // The one opened last in this visit, which takes the keyboard; one kept from before does not.
  const [fresh, setFresh] = useState<string>();
  // The screen is kept, hidden, between visits, which ends this effect: coming back is another visit.
  useEffect(() => () => setFresh(undefined), []);
  /**
   * Opens a field on lines of `path`. One put away or begun on the same line, or the one `begun` names,
   * takes these lines and stays what it was.
   */
  const comment = (
    path: string,
    { side, from, to }: LineSpan,
    begun: Partial<Pick<LineComment, 'id' | 'head' | 'initial'>> = {},
  ) => {
    const away = open.comments.find(
      (each) => each.away && each.path === path && each.side === side && each.from === from,
    );
    const {
      id = away?.id ?? `comment:${side}:${from}:${path}`,
      head = pr.headSha,
      initial,
    } = begun;
    change(({ comments, others }) => ({
      comments: [
        ...comments.filter((each) => each.id !== id),
        {
          initial,
          ...comments.find((each) => each.id === id),
          ...{ side, from, to, id, path, head, away: false },
        },
      ],
      others,
    }));
    setFresh(id);
  };
  const patch = (id: string, part: Partial<LineComment>) =>
    change(({ comments, others }) => ({
      comments: comments.map((each) => (each.id === id ? { ...each, ...part } : each)),
      others,
    }));
  const shown = open.comments.filter(({ away }) => !away);
  return {
    comments: shown,
    fresh,
    comment,
    /** Takes the lines up to `line` into the comment last begun on that side of `path`. */
    extend: (path: string, side: LineSpan['side'], line: number) => {
      const last = shown.filter((each) => each.path === path && each.side === side).at(-1);
      comment(path, { side, from: last?.from ?? line, to: line }, { id: last?.id });
    },
    /** Puts a comment away as it is, for its line to bring back. */
    putAway: (id: string) => patch(id, { away: true }),
    /** Makes a comment being written a question to the agent, or a comment again. */
    setAsk: (id: string, ask: boolean) => {
      patch(id, { ask });
      setFresh(id);
    },
    /** Whether an answer or an edit is being written. */
    isOpen: (id: string) => open.others.includes(id),
    open: (id: string) => {
      change(({ comments, others }) => ({
        comments,
        others: [...others.filter((each) => each !== id), id],
      }));
      setFresh(id);
    },
    close: (id: string) =>
      change(({ comments, others }) => ({
        comments: comments.filter((each) => each.id !== id),
        others: others.filter((each) => each !== id),
      })),
  };
}

export type PrWriting = ReturnType<typeof usePrWriting>;

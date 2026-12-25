import { useLayoutEffect, useRef, useState } from 'react';
import type { LineSpan } from '@/features/git/diff/notes/useLinePick';
import type { PrRef } from '@/lib/client/projects/prs';
import { useProfileKept } from '@/lib/profileKept';
import { prKey } from '../../prKey';

/** A comment being written on lines of a file, named by the line it was begun on. */
export type LineComment = LineSpan & { id: string; path: string };
/** The fields that are open: comments on lines, the last one begun last, and answers and edits by id. */
type Open = { comments: LineComment[]; others: string[] };

const NONE: Open = { comments: [], others: [] };

/** An answer in a thread, and an edit of a draft, as the fields' ids. */
export const replyId = (thread: string) => `reply:${thread}`;
export const editId = (draft: string) => `edit:${draft}`;

/**
 * What the person is writing on the pull request: which fields are open and where, kept on this
 * machine until each is saved or cancelled. A field's words are its own (WritingField).
 */
export function usePrWriting(pr: PrRef) {
  const [open, keep] = useProfileKept<Open>('pr-writing', prKey(pr), NONE);
  // The one opened last in this visit, which takes the keyboard; one kept from before does not.
  const [fresh, setFresh] = useState<string>();
  // A save ends later, when another field may be open: each change starts from what is open then.
  const latest = useRef(open);
  useLayoutEffect(() => {
    latest.current = open;
  }, [open]);
  const change = (next: (open: Open) => Open) => {
    latest.current = next(latest.current);
    keep(latest.current);
  };
  /** Opens a field on lines of `path`; one begun on the same line takes these lines. */
  const comment = (path: string, span: LineSpan) => {
    const id = `comment:${span.side}:${span.from}:${path}`;
    change(({ comments, others }) => ({
      comments: [...comments.filter((each) => each.id !== id), { ...span, id, path }],
      others,
    }));
    setFresh(id);
  };
  return {
    comments: open.comments,
    fresh,
    comment,
    /** Takes the lines up to `line` into the comment last begun on that side of `path`. */
    extend: (path: string, side: LineSpan['side'], line: number) => {
      const last = latest.current.comments
        .filter((each) => each.path === path && each.side === side)
        .at(-1);
      comment(path, { side, from: last?.from ?? line, to: line });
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

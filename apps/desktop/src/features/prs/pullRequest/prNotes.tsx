import type { PrDraft } from '@mesa/core';
import { endsOf } from '@/features/git/diff/notes/useLinePick';
import { myDrafts, threadOf, undecided } from './drafts';
import { type CardsOf, prCards } from './prCards';
import type { OnLine } from './threads/onLine';
import type { Place } from './threads/threadPlace';
import { CommentField } from './writing/CommentField';
import type { LineComment } from './writing/usePrWriting';

const placeOf = (comment: LineComment) => ({
  path: comment.path,
  line: endsOf(comment).last,
  side: comment.side,
});

/** Where what is said and being written on the pull request goes: under which line, or on none. */
export function prNotes(
  props: CardsOf & {
    /** Whether the diff has a place for a comment there. */
    shows: (place: Place) => boolean;
    /** The diff is the one since my review. */
    since: boolean;
    /** The file open whole over the diff, which has the comments being written on it itself. */
    whole?: string;
  },
) {
  const { pr, acts, threads, writing, asks, shows, since, whole } = props;
  const on = { pr, acts, writing, asks };
  const cards = prCards(props);
  // One field for one comment: two would each keep their own words.
  const onDiff = writing.comments.filter(({ path }) => path !== whole);
  // One that answers a thread is in its card.
  const alone = (draft: PrDraft) => !threadOf(pr, draft) && shows(draft);
  const note = (place: Place, counts: boolean, draw: OnLine['draw']): OnLine => ({
    place,
    counts,
    draw,
  });
  const notes = [
    ...threads.shown.map((thread) =>
      note(thread, true, (placed) => cards.threadCard(thread, placed)),
    ),
    ...undecided(pr)
      .filter(alone)
      .map((finding) => note(finding, true, (placed) => cards.findingCard(finding, placed))),
    ...myDrafts(pr)
      .filter(alone)
      .map((draft) => note(draft, true, (placed) => cards.draftCard(draft, placed))),
    ...asks.answers
      .filter(({ place }) => shows(place))
      .map((answer) => note(answer.place, false, (placed) => cards.answerCard(answer, placed))),
    ...onDiff
      .filter((comment) => shows(placeOf(comment)))
      .map((comment) =>
        note(placeOf(comment), false, (placed) => (
          <CommentField
            key={comment.id}
            {...on}
            comment={comment}
            placed={placed}
            hint
            since={since}
          />
        )),
      ),
  ];
  return {
    ...cards,
    /** The fields of the comments that the diff has no place for, so that none is out of sight. */
    adrift: onDiff
      .filter((comment) => !shows(placeOf(comment)))
      .map((comment) => <CommentField key={comment.id} {...on} comment={comment} placed />),
    /** The answers and the fields of the comments on the file open whole. */
    onWhole: [
      ...asks.answers
        .filter(({ place }) => place.path === whole && place.side === 'new')
        .map((answer) => cards.answerCard(answer, true)),
      ...writing.comments
        .filter(({ path, side }) => path === whole && side === 'new')
        .map((comment) => <CommentField key={comment.id} {...on} comment={comment} />),
    ],
    /** What the diff has on the lines of `path`. */
    on: (path: string) => notes.filter(({ place }) => place.path === path),
  };
}

export type PrNotes = ReturnType<typeof prNotes>;

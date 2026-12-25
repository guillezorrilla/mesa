import type { PrDetail, PrDraft } from '@mesa/core';
import { endsOf } from '@/features/git/diff/notes/useLinePick';
import { myDrafts } from './drafts';
import type { OnLine } from './threads/onLine';
import { ThreadCard } from './threads/ThreadCard';
import type { Place, Thread } from './threads/threadPlace';
import type { PrThreads } from './threads/usePrThreads';
import type { PrActs } from './usePrActs';
import { CommentField } from './writing/CommentField';
import { DraftNote } from './writing/DraftNote';
import { ReplyField } from './writing/ReplyField';
import { type LineComment, type PrWriting, replyId } from './writing/usePrWriting';

/** Where what is said and being written on the pull request goes: under which line, or on none. */
export function prNotes(props: {
  pr: PrDetail;
  acts: PrActs;
  threads: PrThreads;
  writing: PrWriting;
  /** Whether the diff has a place for a comment there. */
  shows: (place: Place) => boolean;
  /** The diff is the one since my review. */
  since: boolean;
  /** The file open whole over the diff, which has the comments being written on it itself. */
  whole?: string;
  onDiscard: (draft: PrDraft) => void;
}) {
  const { pr, acts, threads, writing, shows, since, whole, onDiscard } = props;
  const on = { pr, acts, writing };
  const threadOf = (draft: PrDraft) =>
    draft.replyTo === undefined ? undefined : pr.threads.find(({ id }) => id === draft.replyTo);
  const draftCard = (draft: PrDraft, placed: boolean) => (
    <DraftNote key={draft.id} {...on} draft={draft} card placed={placed} onDiscard={onDiscard} />
  );
  const threadCard = (thread: Thread, placed: boolean) => {
    const answers = myDrafts(pr).filter((draft) => threadOf(draft) === thread);
    const mine = answers.length > 0 || writing.isOpen(replyId(thread.id));
    return (
      <ThreadCard
        key={thread.id}
        thread={thread}
        open={threads.isOpen(thread, mine)}
        selected={thread.id === threads.selected}
        placed={placed}
        onOpen={(open) => threads.setOpen(thread.id, open)}
        onResolve={
          // Only GitHub's threads can be resolved from here.
          pr.provider === 'github'
            ? async (resolved) => {
                if (await acts.resolve(thread.id, resolved)) threads.settle(thread.id);
              }
            : undefined
        }
      >
        {answers.map((draft) => (
          <DraftNote key={draft.id} {...on} draft={draft} onDiscard={onDiscard} />
        ))}
        <ReplyField {...on} thread={thread} />
      </ThreadCard>
    );
  };
  const placeOf = (comment: LineComment) => ({
    path: comment.path,
    line: endsOf(comment).last,
    side: comment.side,
  });
  // One field for one comment: two would each keep their own words.
  const onDiff = writing.comments.filter(({ path }) => path !== whole);
  return {
    threadCard,
    draftCard,
    /** The thread a draft of mine answers. */
    threadOf,
    /** The fields of the comments that the diff has no place for, so that none is out of sight. */
    adrift: onDiff
      .filter((comment) => !shows(placeOf(comment)))
      .map((comment) => <CommentField key={comment.id} {...on} comment={comment} placed />),
    /** The fields of the comments on the file open whole. */
    onWhole: writing.comments
      .filter(({ path, side }) => path === whole && side === 'new')
      .map((comment) => <CommentField key={comment.id} {...on} comment={comment} />),
    /** What the diff has on the lines of `path`. */
    on: (path: string): OnLine[] => [
      ...threads.shown
        .filter((thread) => thread.path === path)
        .map((thread) => ({
          key: thread.id,
          place: thread,
          counts: true,
          draw: (placed: boolean) => threadCard(thread, placed),
        })),
      ...myDrafts(pr)
        .filter((draft) => draft.path === path && !threadOf(draft) && shows(draft))
        .map((draft) => ({
          key: draft.id,
          place: draft,
          counts: true,
          draw: (placed: boolean) => draftCard(draft, placed),
        })),
      ...onDiff
        .filter((comment) => comment.path === path && shows(placeOf(comment)))
        .map((comment) => ({
          key: comment.id,
          place: placeOf(comment),
          counts: false,
          draw: (placed: boolean) => (
            <CommentField
              key={comment.id}
              {...on}
              comment={comment}
              placed={placed}
              hint
              since={since}
            />
          ),
        })),
    ],
  };
}

export type PrNotes = ReturnType<typeof prNotes>;

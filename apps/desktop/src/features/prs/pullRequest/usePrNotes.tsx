import type { PrDetail, PrDraft } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { lineLabel } from '@/features/git/diff/notes/lineLabel';
import { endsOf } from '@/features/git/diff/notes/useLinePick';
import type { LinesPlace } from '@/lib/client/projects/prs';
import type { OnLine } from './threads/onLine';
import { ThreadCard } from './threads/ThreadCard';
import { type Place, shortPlace, type Thread } from './threads/threadPlace';
import type { PrThreads } from './threads/usePrThreads';
import type { PrActs } from './usePrActs';
import { DraftText } from './writing/DraftText';
import { SinceField } from './writing/SinceField';
import { editId, type LineComment, type PrWriting, replyId } from './writing/usePrWriting';
import { WritingField } from './writing/WritingField';

const EXTEND_HINT = 'Shift and another plus for several lines';

/** What is said and being written on the pull request, each drawn with what can be done with it. */
export function usePrNotes(props: {
  pr: PrDetail;
  acts: PrActs;
  threads: PrThreads;
  writing: PrWriting;
  /** Whether the diff has a place for a comment there. */
  shows: (place: Place) => boolean;
  /** The file open whole over the diff, which has the fields of its new lines itself. */
  whole?: string;
  onDiscard: (draft: PrDraft) => void;
}) {
  const { pr, acts, threads, writing, shows, whole } = props;
  // A finding is not mine until I decide on it.
  const mine = pr.drafts.filter((draft) => !draft.finding);
  const threadOf = (draft: PrDraft) =>
    draft.replyTo === undefined ? undefined : pr.threads.find(({ id }) => id === draft.replyTo);
  /** A draft's words being edited; nothing while they are not. */
  const editField = (draft: PrDraft) => {
    const id = editId(draft.id);
    return writing.isOpen(id) ? (
      <WritingField
        key={draft.id}
        pr={pr}
        id={id}
        name={`Edit draft on ${shortPlace(draft)}`}
        label="Edit your draft"
        placeholder="Your comment"
        initial={draft.body}
        save="Save draft"
        focus={writing.fresh === id}
        onSave={(text) => acts.editDraft(draft.id, text)}
        onClose={() => writing.close(id)}
      />
    ) : undefined;
  };
  const draftText = (draft: PrDraft, placed: boolean) => (
    <DraftText
      draft={draft}
      placed={placed}
      onEdit={() => writing.open(editId(draft.id))}
      onDiscard={() => props.onDiscard(draft)}
    />
  );
  const draftCard = (draft: PrDraft, placed: boolean) =>
    editField(draft) ?? (
      <article
        key={draft.id}
        aria-label={`Your draft, ${shortPlace(draft)}`}
        className="my-1.5 max-w-3xl rounded-md border bg-background px-3 pt-1.5 pb-3 font-sans"
      >
        {draftText(draft, placed)}
      </article>
    );
  const threadCard = (thread: Thread, placed: boolean) => {
    const id = replyId(thread.id);
    const answers = mine.filter((draft) => threadOf(draft) === thread);
    const replying = writing.isOpen(id);
    return (
      <ThreadCard
        key={thread.id}
        thread={thread}
        open={threads.isOpen(thread, replying || answers.length > 0)}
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
          <div key={draft.id}>{editField(draft) ?? draftText(draft, false)}</div>
        ))}
        {replying ? (
          <WritingField
            pr={pr}
            id={id}
            name={`Reply on ${shortPlace(thread)}`}
            label="Your reply"
            placeholder={`Reply to ${thread.comments.at(-1)?.author ?? thread.author}`}
            save="Add draft"
            focus={writing.fresh === id}
            onSave={(text) => acts.draft({ replyTo: thread.id }, text)}
            onClose={() => writing.close(id)}
          />
        ) : (
          <Button
            variant="outline"
            size="xs"
            className="justify-self-start"
            onClick={() => writing.open(id)}
          >
            Reply
          </Button>
        )}
      </ThreadCard>
    );
  };
  const commentField = (
    comment: LineComment,
    options: { placed?: boolean; hint?: boolean; since?: boolean } = {},
  ) => {
    const { id, path, side } = comment;
    const { first, last } = endsOf(comment);
    const lines = lineLabel(first, last, side);
    const place: LinesPlace = { path, line: last, side, ...(last > first ? { from: first } : {}) };
    const Field = options.since ? SinceField : WritingField;
    return (
      <Field
        key={id}
        pr={pr}
        id={id}
        place={place}
        name={`Comment on ${lines.toLowerCase()}`}
        label={options.placed ? `${path}, ${lines.toLowerCase()}` : lines}
        placeholder={`A comment for ${pr.author}`}
        save="Add draft"
        hint={options.hint ? EXTEND_HINT : undefined}
        focus={writing.fresh === id}
        onSave={(text) => acts.draft(place, text)}
        onClose={() => writing.close(id)}
      />
    );
  };
  /** My drafts that no thread shows. */
  const apart = mine.filter((draft) => !threadOf(draft));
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
    commentField,
    threadOf,
    /** Comments being written on what the diff does not show, so that none is out of sight. */
    adrift: onDiff.filter((comment) => !shows(placeOf(comment))),
    /** What the diff has on the lines of `path`; `since`: it is the one since my review. */
    on: (path: string, since: boolean): OnLine[] => [
      ...threads.shown
        .filter((thread) => thread.path === path)
        .map((thread) => ({
          key: thread.id,
          place: thread,
          counts: true,
          draw: (placed: boolean) => threadCard(thread, placed),
        })),
      ...apart
        .filter((draft) => draft.path === path && shows(draft))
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
          draw: (placed: boolean) => commentField(comment, { placed, hint: true, since }),
        })),
    ],
  };
}

export type PrNotes = ReturnType<typeof usePrNotes>;

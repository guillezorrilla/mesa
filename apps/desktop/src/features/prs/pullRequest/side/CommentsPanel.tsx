import type { PrDetail, PrDraft } from '@mesa/core';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import type { Answer } from '../asking/usePrAsks';
import { myDrafts } from '../drafts';
import { FindingsGroup } from '../findings/FindingsGroup';
import type { PrNotes } from '../prNotes';
import { CommentText } from '../threads/CommentText';
import { ThreadState } from '../threads/ThreadState';
import type { Thread } from '../threads/threadPlace';
import type { PrActs } from '../usePrActs';
import type { PrReviewState } from '../usePrReview';
import { CommentRow } from './CommentRow';

/**
 * Every comment on the pull request: the findings to decide on, my unsent drafts, the agent's answers
 * to me, the threads, and what is on no line.
 */
export function CommentsPanel(props: {
  pr: PrDetail;
  acts: PrActs;
  /** The project's agent, for a finding that does not say who it is from. */
  who: string;
  /** The ways to go to a comment, and which there are a line for. */
  review: Pick<
    PrReviewState,
    'threads' | 'findings' | 'inDiff' | 'canGoTo' | 'goToThread' | 'goToPlace' | 'goToFinding'
  >;
  /** Draws a comment whole, for one the diff has no file of. */
  notes: PrNotes;
  answers: readonly Answer[];
  onDiscard: (draft: PrDraft) => void;
}) {
  const { pr, review, notes, answers } = props;
  const { threads, findings } = review;
  const { conversation } = pr;
  const drafts = myDrafts(pr);
  const open = threads.all.filter((thread) => !thread.resolved);
  const resolved = threads.all.filter((thread) => thread.resolved);
  const row = (thread: Thread) => {
    const selected = thread.id === threads.selected;
    const replies = thread.comments.length - 1;
    const answered = threads.answers.includes(thread);
    return (
      <li key={thread.id}>
        <CommentRow
          place={thread}
          who={thread.mine ? 'You' : thread.author}
          body={thread.body}
          selected={selected}
          state={<ThreadState thread={thread} />}
          note={
            replies > 0 && (
              <>
                {replies === 1 ? '1 reply' : `${replies} replies`}
                {answered && <span className="text-state-waiting">, new since you wrote</span>}
              </>
            )
          }
          onGo={() => review.goToThread(thread)}
        />
        {selected && !review.inDiff(thread.path) && notes.threadCard(thread, false)}
      </li>
    );
  };
  const none = [findings, drafts, answers, threads.all, conversation].every((all) => !all.length);
  if (none) return <Muted className="px-4 py-3">No comments yet.</Muted>;
  // The one gone to is never behind a folded group.
  const inResolved = resolved.some(({ id }) => id === threads.selected);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-3 px-3 py-2">
      {findings.length > 0 && (
        <FindingsGroup
          findings={findings}
          selected={threads.selected}
          who={props.who}
          acts={props.acts}
          notes={notes}
          canGoTo={review.canGoTo}
          onGo={review.goToFinding}
          onDiscard={props.onDiscard}
        />
      )}
      {drafts.length > 0 && (
        <FoldGroup name="Your drafts" count={drafts.length}>
          <ul>
            {drafts.map((draft) => {
              const thread = notes.threadOf(draft);
              const shown = review.canGoTo(draft);
              // Nothing else shows this one, so here is where it is changed.
              if (!thread && !shown) return <li key={draft.id}>{notes.draftCard(draft, true)}</li>;
              const go = () => (thread ? review.goToThread(thread) : review.goToPlace(draft));
              return (
                <li key={draft.id} className="grid justify-items-start">
                  <CommentRow place={draft} who="You" body={draft.body} onGo={go} />
                  <Button
                    variant="ghost"
                    size="xs"
                    className="ml-0.5 text-muted-foreground"
                    onClick={() => props.onDiscard(draft)}
                  >
                    Discard
                  </Button>
                </li>
              );
            })}
          </ul>
        </FoldGroup>
      )}
      {answers.length > 0 && (
        <FoldGroup name="Answers to you" count={answers.length}>
          <ul>
            {answers.map((answer) => (
              <li key={answer.id}>
                {review.canGoTo(answer.place) ? (
                  <CommentRow
                    place={answer.place}
                    body={answer.question}
                    onGo={() => review.goToPlace(answer.place)}
                  />
                ) : (
                  notes.answerCard(answer, true)
                )}
              </li>
            ))}
          </ul>
        </FoldGroup>
      )}
      {open.length > 0 && (
        <FoldGroup name="Open" count={open.length}>
          <ul>{open.map(row)}</ul>
        </FoldGroup>
      )}
      {resolved.length > 0 && (
        <FoldGroup
          key={String(inResolved)}
          name="Resolved"
          count={resolved.length}
          folded={!inResolved}
        >
          <ul>{resolved.map(row)}</ul>
        </FoldGroup>
      )}
      {conversation.length > 0 && (
        <FoldGroup name="Conversation" count={conversation.length}>
          <ol className="grid gap-4 px-2.5 py-2">
            {conversation.map((comment, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: a conversation only grows at its end.
              <li key={i}>
                <CommentText comment={comment} />
              </li>
            ))}
          </ol>
        </FoldGroup>
      )}
    </div>
  );
}

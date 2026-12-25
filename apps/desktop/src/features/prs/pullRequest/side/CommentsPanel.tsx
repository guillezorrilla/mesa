import type { PrDetail, PrDraft } from '@mesa/core';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { AnswersGroup } from '../asking/AnswersGroup';
import type { Answer } from '../asking/usePrAsks';
import { myDrafts } from '../drafts';
import { FindingsGroup } from '../findings/FindingsGroup';
import type { PrNotes } from '../prNotes';
import type { PrReviewState } from '../reading/usePrReview';
import { NewTag } from '../threads/NewTag';
import { isNewAnswer } from '../threads/newAnswer';
import { SaidComment } from '../threads/SaidComment';
import { ThreadState } from '../threads/ThreadState';
import type { Thread } from '../threads/threadPlace';
import type { PrActs } from '../usePrActs';
import { DraftsGroup } from '../writing/DraftsGroup';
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
    const last = thread.comments.at(-1);
    if (!last) return null;
    return (
      <li key={thread.id}>
        <CommentRow
          place={thread}
          face={<PersonAvatar name={last.author} me={last.mine} size="md" />}
          who={last.mine ? 'You' : last.author}
          body={last.body}
          selected={selected}
          state={
            <>
              <ThreadState thread={thread} grouped />
              {isNewAnswer(pr, thread, last) && <NewTag />}
            </>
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
          pr={pr}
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
        <DraftsGroup
          pr={pr}
          drafts={drafts}
          review={review}
          notes={notes}
          onDiscard={props.onDiscard}
        />
      )}
      {answers.length > 0 && <AnswersGroup answers={answers} review={review} notes={notes} />}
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
          <ol className="grid grid-cols-[minmax(0,1fr)] gap-5 px-2 py-2">
            {conversation.map((comment, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: a conversation only grows at its end.
              <li key={i} className="group/said">
                <SaidComment pr={pr} comment={comment} />
              </li>
            ))}
          </ol>
        </FoldGroup>
      )}
    </div>
  );
}

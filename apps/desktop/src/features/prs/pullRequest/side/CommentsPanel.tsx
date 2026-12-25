import type { PrDetail, PrDraft } from '@mesa/core';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { CommentText } from '../threads/CommentText';
import { ThreadState } from '../threads/ThreadState';
import type { Thread } from '../threads/threadPlace';
import type { PrThreads } from '../threads/usePrThreads';
import type { PrNotes } from '../usePrNotes';
import { CommentRow } from './CommentRow';

/** Every comment on the pull request: my unsent drafts, the threads, and what is on no line. */
export function CommentsPanel(props: {
  pr: PrDetail;
  threads: PrThreads;
  /** Draws a comment whole, for one the diff has no file of. */
  notes: PrNotes;
  /** Whether the diff has the file, so that there is a line to go to. */
  inDiff: (path: string | null) => boolean;
  onGo: (thread: Thread) => void;
  onGoToDraft: (draft: PrDraft) => void;
  canGoTo: (draft: PrDraft) => boolean;
  onDiscard: (draft: PrDraft) => void;
}) {
  const { pr, threads, notes, inDiff } = props;
  const { drafts, conversation } = pr;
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
          onGo={() => props.onGo(thread)}
        />
        {selected && !inDiff(thread.path) && notes.threadCard(thread, false)}
      </li>
    );
  };
  if (!drafts.length && !threads.all.length && !conversation.length)
    return <Muted className="px-4 py-3">No comments yet.</Muted>;
  // The one gone to is never behind a folded group.
  const inResolved = resolved.some(({ id }) => id === threads.selected);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-3 px-3 py-2">
      {drafts.length > 0 && (
        <FoldGroup name="Your drafts" count={drafts.length}>
          <ul>
            {drafts.map((draft) => {
              const thread = notes.threadOf(draft);
              const shown = props.canGoTo(draft);
              // Nothing else shows this one, so here is where it is changed.
              if (!draft.finding && !thread && !shown)
                return <li key={draft.id}>{notes.draftCard(draft, true)}</li>;
              const go = () => (thread ? props.onGo(thread) : props.onGoToDraft(draft));
              return (
                <li key={draft.id} className="grid justify-items-start">
                  <CommentRow
                    place={draft}
                    who="You"
                    body={draft.body}
                    onGo={thread || shown ? go : undefined}
                  />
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

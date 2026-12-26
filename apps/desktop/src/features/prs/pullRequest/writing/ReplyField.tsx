import type { PrDetail } from '@mesa/core';
import { useRef } from 'react';
import { shortPlace, type Thread } from '../threads/threadPlace';
import type { PrActs } from '../usePrActs';
import { type PrWriting, replyId } from './usePrWriting';
import { WritingField } from './WritingField';

/** Where to answer a thread, at the foot of its card: a press makes it the field, in its place. */
export function ReplyField(props: {
  pr: PrDetail;
  acts: Pick<PrActs, 'draft'>;
  writing: PrWriting;
  thread: Thread;
}) {
  const { thread, writing } = props;
  const id = replyId(thread.id);
  const closed = useRef(false);
  const other = thread.comments.filter(({ mine }) => !mine).at(-1)?.author;
  const words = `Reply to ${other ?? 'this thread'}`;
  if (!writing.isOpen(id))
    return (
      <button
        // The keyboard comes back here once the field is closed.
        ref={(button) => {
          if (closed.current) button?.focus();
          closed.current = false;
        }}
        type="button"
        className="h-9 w-full cursor-text truncate rounded-md border border-input bg-background px-3 text-left text-muted-foreground text-sm outline-none hover:border-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/80"
        onClick={() => writing.open(id)}
      >
        {words}
      </button>
    );
  return (
    <WritingField
      pr={props.pr}
      id={id}
      name={`Reply on ${shortPlace(thread)}`}
      label="Your reply"
      bare
      placeholder={words}
      save="Add draft"
      hint="Stays a draft until you finish the review"
      focus={writing.fresh === id}
      onSave={(text) => props.acts.draft({ replyTo: thread.id }, text)}
      onClose={() => {
        closed.current = true;
        writing.close(id);
      }}
    />
  );
}

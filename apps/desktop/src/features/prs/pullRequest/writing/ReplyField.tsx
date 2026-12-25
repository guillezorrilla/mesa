import type { PrDetail } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { shortPlace, type Thread } from '../threads/threadPlace';
import type { PrActs } from '../usePrActs';
import { type PrWriting, replyId } from './usePrWriting';
import { WritingField } from './WritingField';

/** Reply, and the answer being written once it is pressed. */
export function ReplyField(props: {
  pr: PrDetail;
  acts: Pick<PrActs, 'draft'>;
  writing: PrWriting;
  thread: Thread;
}) {
  const { thread, writing } = props;
  const id = replyId(thread.id);
  if (!writing.isOpen(id))
    return (
      <Button
        variant="outline"
        size="xs"
        className="justify-self-start"
        onClick={() => writing.open(id)}
      >
        Reply
      </Button>
    );
  return (
    <WritingField
      pr={props.pr}
      id={id}
      name={`Reply on ${shortPlace(thread)}`}
      label="Your reply"
      placeholder={`Reply to ${thread.comments.at(-1)?.author ?? thread.author}`}
      save="Add draft"
      focus={writing.fresh === id}
      onSave={(text) => props.acts.draft({ replyTo: thread.id }, text)}
      onClose={() => writing.close(id)}
    />
  );
}

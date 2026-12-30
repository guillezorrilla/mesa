import type { PrRef } from '@/lib/client/projects/prs';
import { followId, type PrWriting } from '../writing/usePrWriting';
import { useSave } from '../writing/useSave';
import { WritingField } from '../writing/WritingField';
import { ReviewAgentItems } from './ReviewAgentItems';
import type { Answer, PrAsks } from './usePrAsks';

/** Another question on the same lines, asked with the turns before it. */
export function FollowUpField(props: {
  pr: PrRef;
  asks: Pick<PrAsks, 'ask' | 'agents'>;
  writing: PrWriting;
  answer: Answer;
}) {
  const { pr, asks, writing, answer } = props;
  const id = followId(answer.id);
  const { busy } = useSave(pr, id);
  const who = asks.agents.name;
  return (
    <WritingField
      pr={pr}
      id={id}
      name="Your follow-up"
      label="Your follow-up"
      bare
      placeholder={`Ask ${who} a follow-up`}
      save={busy ? 'Asking' : `Ask ${who}`}
      saveMenu={<ReviewAgentItems agents={asks.agents} />}
      hint={busy ? `${who} is reading the code. This can take a minute.` : undefined}
      focus={writing.fresh === id}
      onSave={(text, stopped) => asks.ask(answer.place, text, stopped, answer)}
      stops
      onClose={() => writing.close(id)}
    />
  );
}

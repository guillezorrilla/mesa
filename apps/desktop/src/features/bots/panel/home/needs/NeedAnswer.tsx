import type { ItemNeed } from '@mesa/core';
import { useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { MarkdownView } from '@/components/text/MarkdownView';
import { PROSE } from '@/components/text/prose';
import { PendingPromptCard } from '@/features/sessions/answer/PendingPromptCard';
import { WorkerQuestionField } from '@/features/sessions/crew/questions/WorkerQuestionField';
import { GateOptions } from '@/features/tasks/GateOptions';
import { cn } from '@/lib/utils';

/**
 * What an item waits for, answered in place as the Crew panel's Your choice answers it: a gate by
 * an option or in the person's words, a worker's question in words, its prompt as its chat does.
 */
export function NeedAnswer(props: {
  need: ItemNeed;
  /** The box for a typed answer shows at once. */
  open?: boolean;
  onDone: () => Promise<unknown>;
}) {
  const { need, onDone } = props;
  const [refused, setRefused] = useState<string>();
  if (need.kind === 'prompt')
    return <PendingPromptCard quiet session={need.session} className="mx-0 mt-0" />;
  if (need.kind === 'question')
    return (
      <div className="grid gap-2">
        <p className="whitespace-pre-wrap font-medium">{need.question.text}</p>
        <WorkerQuestionField
          question={need.question.id}
          label={`Answer ${need.question.text}`}
          placeholder="Type your answer"
          replyingTo={props.open ? need.question.text : undefined}
          onAnswered={() => void onDone()}
        />
      </div>
    );
  if (need.kind === 'handed')
    return (
      <div className={cn(PROSE, 'min-w-0 break-words text-sm')}>
        <MarkdownView text={need.text || 'Handed over to you. Mark it done, or hand it on.'} />
      </div>
    );
  return (
    <div className="grid gap-2">
      <p className="font-medium">{need.gate.question}</p>
      <GateOptions
        gate={need.gate}
        typed={props.open ? 'open' : 'button'}
        onDone={(why) => {
          setRefused(why);
          return onDone();
        }}
      />
      {refused && <ErrorLine className="text-xs">{refused}</ErrorLine>}
    </div>
  );
}

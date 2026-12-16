import type { ItemNeed } from '@mesa/core';
import { useState } from 'react';
import { PendingPromptCard } from '@/features/sessions/answer/PendingPromptCard';
import { WorkerQuestionField } from '@/features/sessions/selected/WorkerQuestionField';
import { GateOptions } from '@/features/tasks/GateOptions';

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
      {refused && (
        <p role="alert" className="text-destructive text-xs">
          {refused}
        </p>
      )}
    </div>
  );
}

/** Since when `need` waits, a prompt's being its session's to say. */
export const needSince = (need: ItemNeed) =>
  need.kind === 'gate' ? need.gate.at : need.kind === 'question' ? need.question.at : undefined;

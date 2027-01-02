import type { Gate } from '@mesa/core';
import { Pencil } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { AnswerField } from '@/features/sessions/answer/AnswerField';
import { forgetAnswer, useAnswerDraft } from '@/features/sessions/answer/answerDraft';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';

/**
 * One button per option of an open decision gate (CONTEXT.md, Decision gate), named by its
 * question, the one its asker would pick marked: a click resolves it as `mesa gates resolve` does,
 * the app being a person outside any Mesa window. `onDone` gets a refused resolve's reason
 * (resolved elsewhere first), to show where it outlives the gate, and reads the list again; the
 * buttons stay off until it has.
 */
export function GateOptions(props: {
  gate: Pick<Gate, 'id' | 'options' | 'question' | 'recommend'>;
  /** Offers an answer in the person's own words too: behind a button, or `open` at once. */
  typed?: 'button' | 'open';
  onDone: (refused?: string) => Promise<unknown>;
}) {
  const { gate, typed } = props;
  const call = useCall();
  const { acting, act } = useAct();
  const [kept] = useAnswerDraft(gate.id);
  // An answer typed before shows again, and the keyboard goes to the box only on the button.
  const [pressed, setPressed] = useState(false);
  const typing = pressed || typed === 'open' || (typed && kept !== '');
  const resolve = (option: string, ownWords?: boolean) =>
    act(async () => {
      const resolved = await call('gates.resolve', { id: gate.id, option, ownWords });
      if (resolved.ok) forgetAnswer(gate.id);
      await props.onDone(resolved.ok ? undefined : resolved.error.message);
      return undefined;
    });
  return (
    <div className="grid gap-2">
      <fieldset className="flex flex-wrap gap-1.5" aria-label={gate.question}>
        {gate.options.map((option) => (
          <Button
            key={option}
            size="xs"
            variant="outline"
            disabled={acting}
            onClick={() => void resolve(option)}
          >
            {option}
            {option === gate.recommend && (
              <span className="rounded-full bg-state-idle/15 px-1.5 font-normal text-[11px] text-state-idle">
                Recommended
              </span>
            )}
          </Button>
        ))}
        {typed && !typing && (
          <Button size="xs" variant="ghost" onClick={() => setPressed(true)}>
            <Pencil aria-hidden /> Type your answer
          </Button>
        )}
      </fieldset>
      {typing && (
        <AnswerField
          to={gate.id}
          label={`Answer ${gate.question}`}
          placeholder="Type your answer"
          replyingTo={typed === 'open' ? gate.question : undefined}
          autoFocus={pressed}
          onAnswer={(answer) => resolve(answer, true)}
        />
      )}
    </div>
  );
}

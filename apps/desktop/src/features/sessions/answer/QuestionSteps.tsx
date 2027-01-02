import type { PromptQuestion } from '@mesa/core';
import type { QuestionAnswer } from '@mesa/core/browser';
import { Check, MessageCircleQuestion } from 'lucide-react';
import { useId } from 'react';
import { Spinner } from '@/components/status/Spinner';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { OptionTile } from './OptionTile';
import { useQuestionSteps } from './useQuestionSteps';

/**
 * A prompt of several questions, or of one that takes several choices: one question at a time with
 * its place among them, Back and Next, and one send at the end.
 */
export function QuestionSteps(props: {
  /** The prompt's id, which what is picked and typed is kept by. */
  to: string;
  questions: PromptQuestion[];
  acting: boolean;
  onAnswer: (answers: QuestionAnswer[]) => void;
}) {
  const { questions, acting } = props;
  const id = useId();
  const { at, question, draft, last, ready, pick, type, back, next } = useQuestionSteps(
    props.to,
    questions,
    props.onAnswer,
  );
  if (!question) return null;
  const count = questions.length;
  const group = { role: question.multi ? 'group' : 'radiogroup', 'aria-labelledby': id };
  return (
    <form
      className="grid gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        if (ready && !acting) next();
      }}
    >
      <header className="flex items-start gap-2">
        <MessageCircleQuestion
          aria-hidden
          className="mt-0.5 size-4 shrink-0 text-muted-foreground"
        />
        <div className="min-w-0 flex-1" aria-live="polite">
          <p id={id} className="font-semibold">
            {question.question}
          </p>
          {question.multi && <Muted>Pick any that fit</Muted>}
        </div>
        {count > 1 && (
          <Muted className="shrink-0 tabular-nums">
            {at + 1} of {count}
          </Muted>
        )}
      </header>
      <div {...group} className="grid gap-1.5">
        {question.options.map((option, i) => {
          const picked = draft.options.includes(option.id);
          return (
            <OptionTile
              key={`${at}-${option.id}`}
              option={option}
              describedBy={`${id}-${option.id}`}
              mark={picked ? <Check aria-hidden className="size-3.5 text-foreground" /> : i + 1}
              role={question.multi ? 'checkbox' : 'radio'}
              aria-checked={picked}
              disabled={acting}
              className={picked ? 'border-foreground' : undefined}
              onClick={() => pick(option.id)}
            />
          );
        })}
      </div>
      <Input
        aria-label="Or type your own answer"
        placeholder="Or type your own answer"
        value={draft.text}
        disabled={acting}
        onChange={(event) => type(event.target.value)}
      />
      <div className="flex justify-end gap-2">
        {at > 0 && (
          <Button type="button" size="sm" variant="outline" disabled={acting} onClick={back}>
            Back
          </Button>
        )}
        <Button type="submit" size="sm" disabled={!ready || acting} aria-busy={acting}>
          {acting && <Spinner />}
          {last ? (count > 1 ? `Send ${count} answers` : 'Send answer') : 'Next'}
        </Button>
      </div>
    </form>
  );
}

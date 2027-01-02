import type { Advice } from '@mesa/core';
import { Pencil } from 'lucide-react';
import { useState } from 'react';
import { FactList } from '@/components/lists/FactList';
import { Button } from '@/components/ui/button';
import { AnswerField } from '@/features/sessions/answer/AnswerField';
import { forgetAnswer, useAnswerDraft } from '@/features/sessions/answer/answerDraft';
import { useChange } from '@/lib/calls/useChange';
import { AdviceSubject } from '../../../advisor/AdviceSubject';
import { DetailsButton, NeedCard, NeedTitle } from './NeedCard';

/** The card's words by what it is about: who does what, and what a typed answer is. */
const WORDS = {
  question: { asks: 'asks', typed: 'Type your answer' },
  plan: { asks: 'has a plan', typed: 'Say what to change' },
  'pull-request': { asks: 'has a pull request', typed: 'Tell its session' },
} as const;

/** What an advisor left to the person: what was asked, what it would say and why, answered here. */
export function AdviceCard(props: { entry: Advice; asker: string; onDone: () => Promise<void> }) {
  const { entry, asker } = props;
  const { change, acting } = useChange(props.onDone);
  const [kept] = useAnswerDraft(entry.id);
  const [pressed, setPressed] = useState(false);
  const typing = pressed || kept !== '';
  const [details, setDetails] = useState(false);
  // Only a question's buttons say what the advisor recommends: what it says of the others is read first.
  const open = details || entry.kind !== 'question';
  const words = WORDS[entry.kind];
  const answer = async (of: { answer?: string; because?: string }) => {
    if (await change('advisor.answer', { id: entry.id, ...of })) forgetAnswer(entry.id);
  };
  const offered = entry.options ?? [];
  const options =
    entry.recommendation && !offered.includes(entry.recommendation)
      ? [entry.recommendation, ...offered]
      : offered;
  const why = [entry.reason, ...(entry.forced ?? [])].filter(Boolean).join('\n');
  const title = `${asker} ${words.asks}`;
  return (
    <NeedCard label={title} title={<NeedTitle>{title}</NeedTitle>} at={entry.at}>
      <AdviceSubject entry={entry} />
      <div className="flex flex-wrap gap-1.5">
        {entry.kind === 'plan' && (
          <Button size="xs" disabled={acting} onClick={() => void answer({ answer: 'go' })}>
            Go
          </Button>
        )}
        {entry.kind === 'pull-request' && (
          <Button size="xs" disabled={acting} onClick={() => void answer({})}>
            Done
          </Button>
        )}
        {entry.kind === 'question' &&
          options.map((option) => (
            <Button
              key={option}
              size="xs"
              variant="outline"
              className="h-auto min-h-6 max-w-full whitespace-normal text-left"
              disabled={acting}
              onClick={() => void answer({ answer: option })}
            >
              {option}
              {option === entry.recommendation && (
                <span className="shrink-0 rounded-full bg-state-idle/15 px-1.5 font-normal text-[11px] text-state-idle">
                  Recommended
                </span>
              )}
            </Button>
          ))}
        {!typing && (
          <Button size="xs" variant="ghost" onClick={() => setPressed(true)}>
            <Pencil aria-hidden /> {words.typed}
          </Button>
        )}
        {entry.kind === 'question' && why && (
          <DetailsButton open={open} onToggle={() => setDetails(!open)} />
        )}
      </div>
      {typing && (
        <AnswerField
          to={entry.id}
          autoFocus={pressed}
          label={`${words.typed}: ${title}`}
          placeholder={words.typed}
          onAnswer={(typed) =>
            answer(entry.kind === 'plan' ? { answer: 'change', because: typed } : { answer: typed })
          }
        />
      )}
      {open && (
        <FactList
          facts={[
            ['Recommends', entry.recommendation],
            ['Why it asks you', why],
          ]}
        />
      )}
    </NeedCard>
  );
}

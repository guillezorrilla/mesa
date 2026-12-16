import type { Advice } from '@mesa/core';
import { Pencil } from 'lucide-react';
import { useState } from 'react';
import { warningOf } from '@/components/Toast';
import { Button } from '@/components/ui/button';
import { AnswerField } from '@/features/sessions/answer/AnswerField';
import { useAct } from '@/lib/useAct';
import { useRun } from '@/lib/useCommand';
import { AdviceSubject } from '../../advisor/AdviceSubject';
import { NeedCard } from './NeedCard';

/** The card's words by what it is about: who does what, and what a typed answer is. */
const WORDS = {
  question: { asks: 'asks', typed: 'Type your answer' },
  plan: { asks: 'has a plan', typed: 'Say what to change' },
  'pull-request': { asks: 'has a pull request', typed: 'Tell its session' },
} as const;

/** What an advisor left to the person: what was asked, what it would say and why, answered here. */
export function AdviceCard(props: { entry: Advice; asker: string; onDone: () => Promise<void> }) {
  const { entry, asker } = props;
  const run = useRun();
  const { act, acting } = useAct();
  const [typing, setTyping] = useState(false);
  const words = WORDS[entry.kind];
  const answer = (of: { answer?: string; because?: string }) =>
    act(async () => {
      const done = await run('advisor.answer', { id: entry.id, ...of });
      await props.onDone();
      return done && warningOf(done);
    });
  const offered = entry.options ?? [];
  const options =
    entry.recommendation && !offered.includes(entry.recommendation)
      ? [entry.recommendation, ...offered]
      : offered;
  const why = [entry.reason, ...(entry.forced ?? [])].filter(Boolean).join('\n');
  const title = `${asker} ${words.asks}`;
  return (
    <NeedCard label={title} title={<span className="truncate">{title}</span>} at={entry.at}>
      <AdviceSubject entry={entry} />
      <dl className="grid grid-cols-[4.5rem_minmax(0,1fr)] gap-x-2 gap-y-1">
        {entry.recommendation && (
          <>
            <dt className="text-muted-foreground">Advises</dt>
            <dd className="whitespace-pre-wrap break-words">{entry.recommendation}</dd>
          </>
        )}
        {why && (
          <>
            <dt className="text-muted-foreground">Why you</dt>
            <dd className="whitespace-pre-wrap break-words">{why}</dd>
          </>
        )}
      </dl>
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
          <Button size="xs" variant="ghost" onClick={() => setTyping(true)}>
            <Pencil aria-hidden /> {words.typed}
          </Button>
        )}
      </div>
      {typing && (
        <AnswerField
          autoFocus
          label={`${words.typed}: ${title}`}
          placeholder={words.typed}
          onAnswer={(typed) =>
            answer(entry.kind === 'plan' ? { answer: 'change', because: typed } : { answer: typed })
          }
        />
      )}
    </NeedCard>
  );
}

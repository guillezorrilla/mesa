import type { MoveEnd } from '@mesa/core';
import { CircleCheck } from 'lucide-react';
import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';
import { MoveList } from './MoveList';
import { projectWords } from './moveWords';
import { ProfileName } from './ProfileName';

/** A move whose copy is there: what the person can still do with it, or what they did. */
export type Copied = {
  id: string;
  from: string;
  to: string;
  whole: boolean;
  projects: readonly string[];
  /** It was ended before, and not all of it could go. */
  left?: Ending;
};
export type Ending = 'finish' | 'undo';

function Fate(props: { label: string; children: ReactNode }) {
  return (
    <div className="grid gap-1 px-4 py-3 sm:grid-cols-[6rem_1fr]">
      <dt className="text-muted-foreground">{props.label}</dt>
      <dd className="min-w-0">{props.children}</dd>
    </div>
  );
}

export function CopiedStep(props: {
  copied: Copied;
  /** What the person is asked once more about. */
  asking: Ending | undefined;
  ended: { how: Ending; result: MoveEnd } | undefined;
}) {
  const { copied, asking, ended } = props;
  const from = <ProfileName name={copied.from} />;
  const to = <ProfileName name={copied.to} />;
  if (asking)
    return (
      <dl
        data-testid={`move-ask-${asking}`}
        className="divide-y rounded-lg border bg-card text-sm leading-6"
      >
        {asking === 'finish' ? (
          <>
            <Fate label="Removed">
              The projects in {from}, with their sessions, bots and settings.
              {!copied.whole && ' The notes of these projects leave the old vault too.'}
            </Fate>
            <Fate label="Stays">
              {copied.whole
                ? 'The old vault, with every note in it.'
                : 'The old vault, with all other notes.'}{' '}
              The folders with your code. The copy in {to}.
            </Fate>
          </>
        ) : (
          <>
            <Fate label="Removed">What was copied to {to}.</Fate>
            <Fate label="Stays">
              Everything in {from}. Anything you changed in {to} since the copy.
            </Fate>
          </>
        )}
      </dl>
    );
  if (ended && ended.result.stays.length > 0)
    return (
      <>
        <MoveList name="What is left, and why" open items={ended.result.stays} />
        <Muted size="xs">To remove the rest later, open Move projects again.</Muted>
      </>
    );
  return (
    <div className="flex items-start gap-2.5">
      <CircleCheck aria-hidden className="mt-0.5 size-5 shrink-0 text-state-idle" />
      <p className="min-w-0 break-words text-sm leading-6" data-testid="move-outcome">
        {!ended ? (
          <>
            <span className="font-medium">{projectWords(copied.projects)}</span>{' '}
            {copied.projects.length === 1 ? 'is' : 'are'} in {to} now, and still in {from} too.
          </>
        ) : ended.how === 'finish' ? (
          <>
            <span className="font-medium">{projectWords(copied.projects)}</span>{' '}
            {copied.projects.length === 1 ? 'is' : 'are'} only in {to} now.
          </>
        ) : (
          <>
            The copy is gone from {to}. Everything is still in {from}.
          </>
        )}
      </p>
    </div>
  );
}

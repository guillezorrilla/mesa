import type { BotImprovement, BotImprovements } from '@mesa/core';
import { since } from '@mesa/core/browser';
import { Building2 } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { FactList } from '@/components/lists/FactList';
import { said } from '@/components/status/Toast';
import { FoldedText } from '@/components/text/FoldedText';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { botLabel } from '../../../botName';
import { improvementCounts, improvementTitle, improvementYes, spends } from './improvementWords';
import { DetailsButton, NeedCard } from './NeedCard';

/**
 * What the company improved in this bot: what changed by itself, what stays the person's, and what
 * waits for their yes, each answered on its own.
 */
export function ImprovementCard(props: { news: BotImprovements; onDone: () => Promise<void> }) {
  const now = useNow();
  const { news } = props;
  const [open, setOpen] = useState(false);
  const run = useRun();
  const { act, acting } = useAct();
  const bot = botLabel(news.bot);
  const answer = (change: BotImprovement | undefined, yes: boolean) =>
    void act(async () => {
      const named = { bot: news.bot, change: change?.id ?? '' };
      const done = yes
        ? await run('library.accept', named)
        : await run('library.leaveOut', named).then(() => undefined);
      await props.onDone();
      return done?.on === false
        ? said('It is in, and switched off. Turn it on under Schedule when you want it to run.')
        : undefined;
    });
  const title = news.gone
    ? `${news.company} took this bot out of its library`
    : `${news.company} improved this bot`;
  const { version } = news;
  const from = version && [
    version.author && `From ${version.author}`,
    version.approver && `${version.author ? 'approved' : 'Approved'} by ${version.approver}`,
    news.at && since(news.at, now),
  ];
  return (
    <NeedCard
      mark={news.waits.length ? undefined : <Building2 aria-hidden />}
      label={title}
      title={<span className="text-foreground">{title}</span>}
    >
      {news.gone && <p>{bot} stays here as it is, and is yours from now on.</p>}
      {from && <Muted size="xs">{from.filter(Boolean).join(', ')}</Muted>}
      {news.problem && (
        <p role="status" className="break-words text-state-waiting text-xs">
          Not put in yet: {news.problem}
        </p>
      )}
      {(news.changed.length > 0 || news.kept.length > 0 || news.waits.length > 0) && (
        <p>{improvementCounts(news)}</p>
      )}
      <div className="flex flex-wrap gap-1.5">
        {news.waits.length > 0 && !open && (
          <Button size="xs" onClick={() => setOpen(true)}>
            Review
          </Button>
        )}
        {news.waits.length === 0 && !news.problem && (
          <Button
            size="xs"
            variant="outline"
            disabled={acting}
            onClick={() => answer(undefined, false)}
          >
            Done
          </Button>
        )}
        {(open || news.waits.length === 0) &&
          (news.changed.length > 0 || news.kept.length > 0 || news.waits.length > 0) && (
            <DetailsButton open={open} onToggle={() => setOpen(!open)} />
          )}
      </div>
      {open && news.changed.length > 0 && (
        <Group name="Changed by itself">
          <p>{news.changed.join(', ')}</p>
        </Group>
      )}
      {open && news.kept.length > 0 && (
        <Group name="Yours, kept">
          {news.kept.map((change) => (
            <Change key={change.id} change={change} company={news.company}>
              <Button
                size="xs"
                variant="outline"
                aria-label={`Use theirs: ${change.title}`}
                disabled={acting}
                onClick={() => answer(change, true)}
              >
                {improvementYes(change)}
              </Button>
            </Change>
          ))}
        </Group>
      )}
      {open && news.waits.length > 0 && (
        <Group name="Needs your yes" waits>
          {news.waits.map((change) => (
            <Change key={change.id} change={change} company={news.company}>
              <Button
                size="xs"
                variant="outline"
                aria-label={`No, leave it out: ${change.title}`}
                disabled={acting}
                onClick={() => answer(change, false)}
              >
                No, leave it out
              </Button>
              {change.known && (
                <Button size="xs" disabled={acting} onClick={() => answer(change, true)}>
                  {improvementYes(change)}
                </Button>
              )}
            </Change>
          ))}
        </Group>
      )}
    </NeedCard>
  );
}

const Group = (props: { name: string; waits?: boolean; children: ReactNode }) => (
  <section aria-label={props.name} className="grid gap-2">
    <h4
      className={
        props.waits ? 'font-medium text-state-waiting text-xs' : 'text-muted-foreground text-xs'
      }
    >
      {props.name}
    </h4>
    {props.children}
  </section>
);

/** One change: what it is, how it is here and how the company has it, and its answers. */
function Change(props: { change: BotImprovement; company: string; children: ReactNode }) {
  const { change } = props;
  const [all, setAll] = useState(false);
  const isNew = change.yours === null && !!change.theirs;
  const named = isNew && /^(rule|check-in|skill):/.test(change.part);
  return (
    <div data-testid="bot-improvement" className="grid gap-1.5">
      <p className="break-words font-medium">{improvementTitle(change)}</p>
      {!named && (
        <FactList
          wide
          facts={[
            ['Yours', change.yours ?? 'None'],
            [props.company, change.theirs ?? 'Taken out'],
          ]}
        />
      )}
      {change.asks && <FoldedText text={change.asks} all={all} onAll={setAll} />}
      {!change.known && (
        <Muted size="xs">This Mesa does not know it, so it cannot be put in. Update Mesa.</Muted>
      )}
      {change.known && spends(change) && (
        <Muted size="xs">
          {isNew && named
            ? 'It arrives switched off, and runs on your plan.'
            : 'It runs on your plan.'}
        </Muted>
      )}
      <div className="flex flex-wrap justify-end gap-1.5">{props.children}</div>
    </div>
  );
}

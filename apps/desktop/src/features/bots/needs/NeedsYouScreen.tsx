import type { PersonNeed } from '@mesa/core';
import { CircleCheck } from 'lucide-react';
import { PageHeader } from '@/components/layout/PageHeader';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { askerOf } from '../advisor/AdviceSubject';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import { AdviceCard } from '../panel/home/needs/AdviceCard';
import { ImprovementCard } from '../panel/home/needs/ImprovementCard';
import { ProposalCard } from '../panel/home/needs/ProposalCard';
import { ItemNeedCard, PromptNeedCard, QuestionNeedCard } from '../panel/home/needs/SessionNeeds';
import { type BotSession, type Bots, useBotsContext } from '../useBots';
import { useListKeys } from './useListKeys';

/** What every bot waits on the person for, the oldest first, each answered where it is. */
export function NeedsYouScreen() {
  const bots = useBotsContext();
  const { data, error, refresh } = useCommand('bots.needs');
  useSessionEvents(() => void refresh());
  const needs = data?.needs ?? [];
  const keys = useListKeys(needs.map(keyOf).join('\n'));
  if (!bots || (!data && !error)) return <WorkingState>Loading what needs you</WorkingState>;
  if (!data) return <RetryState message={error?.message ?? ''} onRetry={() => void refresh()} />;
  if (!needs.length)
    return (
      <CenteredState
        icon={CircleCheck}
        title="Nothing needs you"
        message="When a bot asks you something, it shows here."
      />
    );
  const onDone = async () => {
    await Promise.all([refresh(), bots.refresh()]);
  };
  return (
    <div className="mx-auto max-w-3xl">
      <PageHeader title="Needs you" description="From every bot, the oldest first" />
      <ol aria-label="Needs you" {...keys}>
        {needs.map((need, at) => (
          <li
            key={keyOf(need)}
            tabIndex={at ? -1 : 0}
            data-testid="need-row"
            aria-label={`${botLabel(need.bot)}: ${need.title}`}
            className="-mx-3 flex gap-3 rounded-md px-3 py-3 focus-visible:outline-2 focus-visible:outline-ring"
          >
            <Asker need={need} bots={bots} />
            <div className="min-w-0 flex-1">
              <Card need={need} bots={bots} onDone={onDone} />
            </div>
          </li>
        ))}
      </ol>
    </div>
  );
}

/** A prompt asked again is another one. */
const keyOf = (need: PersonNeed) =>
  `${need.kind} ${need.bot} ${need.id}${need.kind === 'prompt' ? ` ${need.at}` : ''}`;

/** The bot that asks, which opens where it asked. */
function Asker({ need, bots }: { need: PersonNeed; bots: Bots }) {
  const label = botLabel(need.bot);
  return (
    <Button
      variant="ghost"
      aria-label={`Open ${label}'s chat`}
      className="h-auto w-16 shrink-0 flex-col gap-1 self-start px-1 py-1 font-normal text-muted-foreground text-xs"
      onClick={() => open(need, bots)}
    >
      <BotAvatar avatar={bots.named(need.bot)?.avatar ?? ''} size={32} />
      <span className="max-w-full truncate">{label}</span>
    </Button>
  );
}

const open = (need: PersonNeed, bots: Bots) =>
  need.session && bots.sessions.some(({ id }) => id === need.session)
    ? bots.openView({ kind: 'session', id: need.session })
    : void bots.openChat(need.bot);

function Card(props: { need: PersonNeed; bots: Bots; onDone: () => Promise<void> }) {
  const { need, bots, onDone } = props;
  const sessions = bots.sessions.filter((row): row is BotSession => row.managed);
  switch (need.kind) {
    case 'item':
      return (
        <ItemNeedCard
          item={need.item}
          sessions={sessions}
          onOpen={() => open(need, bots)}
          onDone={onDone}
        />
      );
    case 'question':
      return <QuestionNeedCard question={need.question} onDone={onDone} />;
    case 'prompt': {
      const row = sessions.find(({ id }) => id === need.session);
      return row ? <PromptNeedCard row={row} bot={need.bot} /> : <p>{need.title}</p>;
    }
    case 'advice':
      return (
        <AdviceCard entry={need.advice} asker={askerOf(need.advice, sessions)} onDone={onDone} />
      );
    case 'proposal':
      return <ProposalCard proposal={need.proposal} onDone={onDone} />;
    case 'improvements':
      return <ImprovementCard news={need.improvements} onDone={onDone} />;
  }
}

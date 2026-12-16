import type { BotPlace, BotPlaceGap } from '@mesa/core';
import { type ReactNode, useEffect, useId } from 'react';
import { Muted } from '@/components/Muted';
import { SectionLabel } from '@/components/SectionLabel';
import { Button } from '@/components/ui/button';
import { SchedulerStep } from '@/features/automations/SchedulerStep';
import { useScheduler } from '@/features/automations/useScheduler';
import { useChange } from '@/lib/useChange';
import { useCommand } from '@/lib/useCommand';
import { botLabel } from '../../botName';
import type { BotWork } from '../useBotWork';
import { NotYetRow, ReadyRow, type SetBot } from './PlaceRows';
import { SlackRow } from './slack/SlackRow';

/** How often Slack is looked at while the tab shows: each look asks Slack itself. */
const SLACK_EVERY_MS = 30_000;

function Group({ name, children }: { name: string; children: ReactNode[] }) {
  const id = useId();
  if (!children.flat().some(Boolean)) return null;
  return (
    <section aria-labelledby={id} className="space-y-1.5">
      <SectionLabel id={id}>{name}</SectionLabel>
      <ul className="divide-y overflow-hidden rounded-lg border bg-card">{children}</ul>
    </section>
  );
}

const isReady = (place: BotPlace): place is BotPlace & { state: 'ready' } =>
  place.state === 'ready';
const isNotYet = (place: BotPlace): place is BotPlace & BotPlaceGap =>
  place.state !== 'ready' && place.state !== 'cannot';

/** Where the bot can be asked beside its chat: Slack, and each Source and forge of its project. */
export function ConnectorsTab({ work }: { work: BotWork }) {
  const { bot, detail, refresh } = work;
  const { change, acting } = useChange(refresh);
  const scheduler = useScheduler();
  const slack = useCommand('slack.status');
  const { refresh: lookAgain } = slack;
  useEffect(() => {
    const timer = window.setInterval(() => void lookAgain(), SLACK_EVERY_MS);
    return () => window.clearInterval(timer);
  }, [lookAgain]);
  if (!detail) return null;
  const { asks } = detail;
  const { project } = bot;
  const name = botLabel(bot.name);
  const set: SetBot = async (key, value) =>
    !!(await change('bots.set', { name: bot.name, change: [[key, value]] }));
  const slackRow = slack.data && (
    <SlackRow key="slack" slack={slack.data} bot={bot.name} onChanged={slack.refreshEverywhere} />
  );
  const slackAsks = slack.data?.status === 'connected';
  // Without a project there is no ticket and no pull request.
  const places = project ? asks.places : [];
  return (
    <div className="space-y-5 p-4">
      {project && asks.on && (
        <SchedulerStep scheduler={scheduler} onInstalled={() => void refresh()} />
      )}
      {project && !asks.on && (
        <div className="flex items-center justify-between gap-3 rounded-lg border px-3 py-2.5">
          <Muted>Asks from tickets and pull requests are off for {name}.</Muted>
          <Button
            size="sm"
            variant="outline"
            disabled={acting}
            onClick={() => void set('asks', 'on')}
          >
            Turn asks on
          </Button>
        </div>
      )}
      <Group name={`Can ask ${name}`}>
        {slackAsks && slackRow}
        {project &&
          places
            .filter(isReady)
            .map((place) => (
              <ReadyRow
                key={place.place}
                place={place}
                asks={asks}
                project={project}
                acting={acting}
                onSet={set}
                onChanged={refresh}
              />
            ))}
      </Group>
      <Group name="Not yet">
        {project &&
          places
            .filter(isNotYet)
            .map((place) => (
              <NotYetRow key={place.place} place={place} project={project} onChanged={refresh} />
            ))}
        {!slackAsks && slackRow}
      </Group>
      {places.map(
        (place) =>
          place.state === 'cannot' && (
            <Muted key={place.place} size="xs">
              {place.reason}
            </Muted>
          ),
      )}
      {!project && (
        <Muted>
          {name} has no project. Give it one in Edit bot to ask it on tickets and pull requests.
        </Muted>
      )}
      {project && !places.length && (
        <Muted>
          {project} has no tracker and no remote on GitHub or Bitbucket yet, so nobody can ask{' '}
          {name} on a ticket or a pull request.
        </Muted>
      )}
    </div>
  );
}

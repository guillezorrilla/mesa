import type { BotPlace, BotPlaceGap } from '@mesa/core';
import { type ReactNode, useId } from 'react';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useScheduler } from '@/features/automations/scheduler/useScheduler';
import { useChange } from '@/lib/calls/useChange';
import { useCommand } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';
import { BotScheduler } from '../../BotScheduler';
import { botLabel } from '../../botName';
import type { BotWork } from '../useBotWork';
import { NotYetRow, ReadyRow, type SetBot } from './PlaceRows';
import { SlackRow } from './slack/SlackRow';

/** How often Slack is looked at while the tab shows: each look asks Slack itself. */
const SLACK_EVERY_MS = 30_000;
/** Until a listener just started is first heard: it takes a second or two. */
const SLACK_STARTING_MS = 3_000;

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

/** Where the bot can be asked beside its chat: Slack, and every Source and forge that can ask. */
export function ConnectorsTab({
  work,
  onProject,
}: {
  work: Pick<BotWork, 'bot' | 'detail' | 'refresh'>;
  /** Opens the setting of its project. */
  onProject: () => void;
}) {
  const { bot, detail, refresh } = work;
  const { change, acting } = useChange(refresh);
  const scheduler = useScheduler();
  const slack = useCommand('slack.status');
  const starting = slack.data?.connected && !slack.data.lastHello && !slack.data.stopped;
  useEvery(slack.refresh, starting ? SLACK_STARTING_MS : SLACK_EVERY_MS);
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
      <Muted>
        Beside its chat, {name} answers in these places. What is asked there runs on this Mac with
        your access.
      </Muted>
      {project && asks.on && (
        <BotScheduler scheduler={scheduler} onInstalled={() => void refresh()} />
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
      {project &&
        asks.others?.map((other) => (
          <Group key={other.project} name={`Also in ${other.project}`}>
            {other.places.map((place) => {
              const shared = { key: place.place, project: other.project, onChanged: refresh };
              if (isReady(place))
                return (
                  <ReadyRow {...shared} place={place} asks={asks} acting={acting} onSet={set} />
                );
              return isNotYet(place) && <NotYetRow {...shared} place={place} />;
            })}
          </Group>
        ))}
      {places.map(
        (place) =>
          place.state === 'cannot' && (
            <Muted key={place.place} size="xs">
              {place.reason}
            </Muted>
          ),
      )}
      {!project && (
        <div className="space-y-2">
          <Muted>{name} has no project. Give it one to ask it on tickets and pull requests.</Muted>
          <Button type="button" size="sm" variant="outline" onClick={onProject}>
            Choose a project
          </Button>
        </div>
      )}
    </div>
  );
}

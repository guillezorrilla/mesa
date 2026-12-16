import type { BotPlace, BotPlaceGap } from '@mesa/core';
import { type ReactNode, useId } from 'react';
import { Muted } from '@/components/Muted';
import { SectionLabel } from '@/components/SectionLabel';
import { warningOf } from '@/components/Toast';
import { Button } from '@/components/ui/button';
import { SchedulerAlert } from '@/features/automations/SchedulerAlert';
import { useAct } from '@/lib/useAct';
import { useCommand, useRun } from '@/lib/useCommand';
import { botLabel } from '../../botName';
import type { BotWork } from '../useBotWork';
import { NotYetRow, ReadyRow, type SetBot } from './PlaceRows';

function Group({ name, children }: { name: string; children: ReactNode[] }) {
  const id = useId();
  if (!children.length) return null;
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

/** Where the bot can be asked beside its chat: each Source and forge of its project, and by whom. */
export function ConnectorsTab({ work }: { work: BotWork }) {
  const { bot, detail, refresh } = work;
  const run = useRun();
  const { act, acting } = useAct();
  const scheduler = useCommand('automations.status');
  if (!detail) return null;
  const { asks } = detail;
  const name = botLabel(bot.name);
  if (!bot.project)
    return (
      <Muted className="p-4">
        {name} has no project, so it is asked only in its chat. Give it one in Edit bot to ask it on
        tickets and pull requests.
      </Muted>
    );
  const project = bot.project;
  const set: SetBot = async (key, value) => {
    let done = false;
    await act(async () => {
      const changed = await run('bots.set', { name: bot.name, change: [[key, value]] });
      done = !!changed;
      await refresh();
      return changed && warningOf(changed);
    });
    return done;
  };
  return (
    <div className="space-y-5 p-4">
      {asks.on && (
        <SchedulerAlert
          scheduler={scheduler.data}
          onChanged={() => void Promise.all([scheduler.refresh(), refresh()])}
        />
      )}
      {!asks.on && (
        <div className="flex items-center justify-between gap-3 rounded-lg border px-3 py-2.5">
          <Muted>Every ask is off: {name} is asked only in its chat.</Muted>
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
        {asks.places.filter(isReady).map((place) => (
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
        {asks.places.filter(isNotYet).map((place) => (
          <NotYetRow key={place.place} place={place} project={project} onChanged={refresh} />
        ))}
      </Group>
      {asks.places.map(
        (place) =>
          place.state === 'cannot' && (
            <Muted key={place.place} size="xs">
              {place.reason}
            </Muted>
          ),
      )}
      {!asks.places.length && (
        <Muted>
          {project} has no tracker and no remote on GitHub or Bitbucket yet, so {name} is asked only
          in its chat.
        </Muted>
      )}
    </div>
  );
}

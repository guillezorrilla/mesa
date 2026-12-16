import type { Bot, ItemGroup } from '@mesa/core';
import { Tabs } from 'radix-ui';
import { useState } from 'react';
import { CountPill } from '@/components/CountPill';
import { botLabel } from '../botName';
import { type BotSession, type Bots, useBotsContext } from '../useBots';
import { HomeTab } from './home/HomeTab';
import { PanelHeader } from './PanelHeader';
import { PausedBanner } from './PausedBanner';
import { useBotWork } from './useBotWork';

/** The side pane's panel of the bot that session `row` belongs to. */
export function BotPanel({ row }: { row: BotSession }) {
  const bots = useBotsContext();
  const bot = bots?.ofSession(row.id);
  return bots && bot && <Panel bots={bots} bot={bot} row={row} />;
}

const TABS = [['home', 'Home']] as const;
type TabId = (typeof TABS)[number][0];

function Panel({ bots, bot, row }: { bots: Bots; bot: Bot; row: BotSession }) {
  const sessions = bots.sessions.filter((each): each is BotSession => each.managed);
  const work = useBotWork(bot, row, sessions);
  const [tab, setTab] = useState<TabId>('home');
  const [only, setOnly] = useState<readonly ItemGroup[]>([]);
  return (
    <section
      aria-label={`${botLabel(bot.name)}'s panel`}
      className="@container flex min-h-0 flex-1 flex-col"
    >
      {bot.paused && (
        <PausedBanner
          bots={bots}
          name={bot.name}
          at={bot.paused.at}
          waiting={work.detail?.waiting ?? []}
          onChanged={work.refresh}
        />
      )}
      <PanelHeader bots={bots} work={work} only={only} onOnly={setOnly} />
      <Tabs.Root
        value={tab}
        onValueChange={(next) => setTab(next as TabId)}
        className="flex min-h-0 flex-1 flex-col"
      >
        <Tabs.List aria-label="Bot" className="flex shrink-0 gap-4 overflow-x-auto border-b px-4">
          {TABS.map(([id, name]) => (
            <Tabs.Trigger
              key={id}
              value={id}
              className="-mb-px flex items-center gap-1.5 whitespace-nowrap border-transparent border-b-2 py-2 text-muted-foreground text-sm outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50 data-[state=active]:border-primary data-[state=active]:text-foreground"
            >
              {name}
              {id === 'home' && work.waits.count > 0 && (
                <>
                  <CountPill count={work.waits.count} />
                  <span className="sr-only">
                    {work.waits.count === 1 ? 'needs you' : 'need you'}
                  </span>
                </>
              )}
            </Tabs.Trigger>
          ))}
        </Tabs.List>
        <Tabs.Content value="home" className="min-h-0 flex-1 overflow-y-auto outline-none">
          <HomeTab work={work} only={only} />
        </Tabs.Content>
      </Tabs.Root>
    </section>
  );
}

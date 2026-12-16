import type { Bot, ItemGroup } from '@mesa/core';
import { Tabs } from 'radix-ui';
import { useState } from 'react';
import { CountPill } from '@/components/CountPill';
import { botLabel } from '../botName';
import { type BotSession, type Bots, useBotsContext } from '../useBots';
import { DashboardTab, type Suggest } from './DashboardTab';
import { GoalsTab } from './goals/GoalsTab';
import { HomeTab } from './home/HomeTab';
import { PanelHeader } from './PanelHeader';
import { PausedBanner } from './PausedBanner';
import { useBotWork } from './useBotWork';

/** The side pane's panel of the bot that session `row` belongs to. */
export function BotPanel({ row, suggest }: { row: BotSession; suggest?: Suggest }) {
  const bots = useBotsContext();
  const bot = bots?.ofSession(row.id);
  return bots && bot && <Panel bots={bots} bot={bot} row={row} suggest={suggest} />;
}

const TABS = [
  ['home', 'Home'],
  ['goals', 'Goals'],
  ['dashboard', 'Dashboard'],
] as const;
type TabId = (typeof TABS)[number][0];

function Panel(props: { bots: Bots; bot: Bot; row: BotSession; suggest?: Suggest }) {
  const { bots, bot, row } = props;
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
        <Tabs.Content value={tab} className="min-h-0 flex-1 overflow-y-auto outline-none">
          {tab === 'home' && <HomeTab work={work} only={only} />}
          {tab === 'goals' && <GoalsTab work={work} />}
          {tab === 'dashboard' && <DashboardTab work={work} suggest={props.suggest} />}
        </Tabs.Content>
      </Tabs.Root>
    </section>
  );
}

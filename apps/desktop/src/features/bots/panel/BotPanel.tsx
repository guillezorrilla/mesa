import type { Bot, ItemGroup } from '@mesa/core';
import { CalendarClock, House, LayoutDashboard, MessagesSquare, Plug, Target } from 'lucide-react';
import { Tabs } from 'radix-ui';
import { useState } from 'react';
import { CountPill } from '@/components/figures/CountPill';
import { ABOVE_TOAST } from '@/components/status/Toast';
import { PanelBody } from '@/features/sessions/pane/PanelBody';
import { cn } from '@/lib/utils';
import { OpenItemContext } from '../activity/openItem';
import { botLabel } from '../botName';
import { TourCard } from '../tour/TourCard';
import { type TourStep, useBotsTourContext } from '../tour/useBotsTour';
import { type BotSession, type Bots, useBotsContext } from '../useBots';
import { ChatsTab, type OpenRun } from './ChatsTab';
import { ConnectorsTab } from './connectors/ConnectorsTab';
import { DashboardTab, type Suggest } from './DashboardTab';
import { GoalsTab } from './goals/GoalsTab';
import { HomeTab } from './home/HomeTab';
import { ItemView } from './item/ItemView';
import { MemoryPage } from './memory/MemoryPage';
import { PanelHeader } from './PanelHeader';
import { PausedBanner } from './PausedBanner';
import { ScheduleTab } from './schedule/ScheduleTab';
import { useBotWork } from './useBotWork';

export type BotTarget = { item: string; tab?: never } | { tab: 'goals'; item?: never };

type BotPanelProps = {
  row: BotSession;
  /** The item or tab opened from the conversation. */
  asked?: BotTarget;
  suggest?: Suggest;
  onRun?: OpenRun;
  shownRun?: string;
};

/** The side pane's panel of the bot that session `row` belongs to. */
export function BotPanel(props: BotPanelProps) {
  const bots = useBotsContext();
  const bot = bots?.ofSession(props.row.id);
  return bots && bot && <Panel {...props} bots={bots} bot={bot} />;
}

const TABS = [
  ['home', 'Home', House],
  ['goals', 'Goals', Target],
  ['schedule', 'Schedule', CalendarClock],
  ['chats', 'Chats', MessagesSquare],
  ['connectors', 'Connectors', Plug],
  ['dashboard', 'Dashboard', LayoutDashboard],
] as const;
type TabId = (typeof TABS)[number][0];
/** The tab each step of the bots tour is about. */
const TOUR_TABS: Partial<Record<TourStep, TabId>> = {
  schedule: 'schedule',
  slack: 'connectors',
  events: 'connectors',
};

function Panel(props: BotPanelProps & { bots: Bots; bot: Bot }) {
  const { bots, bot, asked } = props;
  const touring = useBotsTourContext()?.stepOf(bot.name);
  // A step of the tour shows its tab, over an item asked for.
  const [item, setItem] = useState(touring ? undefined : asked?.item);
  const [tab, setTab] = useState<TabId>((touring && TOUR_TABS[touring]) ?? asked?.tab ?? 'home');
  const [memory, setMemory] = useState(false);
  const [last, setLast] = useState({ asked, touring });
  if (last.asked !== asked || last.touring !== touring) {
    setLast({ asked, touring });
    setMemory(false);
    if (asked && last.asked !== asked) {
      setItem(asked.item);
      if (asked.tab) setTab(asked.tab);
    }
    if (touring && last.touring !== touring) {
      setItem(undefined);
      setTab(TOUR_TABS[touring] ?? 'home');
    }
  }
  const sessions = bots.sessions.filter((each): each is BotSession => each.managed);
  const work = useBotWork(bot, sessions);
  const [only, setOnly] = useState<readonly ItemGroup[]>([]);
  return (
    <PanelBody label={`${botLabel(bot.name)}'s panel`} className="@container">
      {bot.paused && (
        <PausedBanner
          bots={bots}
          name={bot.name}
          at={bot.paused.at}
          waiting={work.detail?.waiting ?? []}
          onChanged={work.refresh}
        />
      )}
      <OpenItemContext value={setItem}>
        {item ? (
          <ItemView
            key={item}
            bots={bots}
            work={work}
            id={item}
            onRun={props.onRun}
            onBack={() => setItem(undefined)}
          />
        ) : memory ? (
          <MemoryPage bot={bot} onBack={() => setMemory(false)} />
        ) : (
          <>
            <PanelHeader
              bots={bots}
              work={work}
              only={only}
              onOnly={setOnly}
              onMemory={() => setMemory(true)}
            />
            <TourCard work={work} suggest={props.suggest} />
            <Tabs.Root
              value={tab}
              onValueChange={(next) => setTab(next as TabId)}
              className="flex min-h-0 flex-1 flex-col"
            >
              <Tabs.List
                aria-label="Bot"
                className="flex shrink-0 scroll-pr-8 gap-1 overflow-x-auto pr-8 pb-1 pl-2.5 [mask-image:linear-gradient(to_right,black_calc(100%-2rem),transparent)] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
              >
                {TABS.map(([id, name, Icon]) => (
                  <Tabs.Trigger
                    key={id}
                    value={id}
                    // One cut off at the edge comes fully into view when picked.
                    onClick={(event) =>
                      event.currentTarget.scrollIntoView({ block: 'nearest', inline: 'nearest' })
                    }
                    className="flex h-8 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-lg px-2.5 text-[13px] text-muted-foreground outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/80 focus-visible:ring-inset data-[state=active]:bg-picked data-[state=active]:font-medium data-[state=active]:text-foreground"
                  >
                    <Icon aria-hidden className="size-4 shrink-0" />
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
              <Tabs.Content
                value={tab}
                className={cn('min-h-0 flex-1 overflow-y-auto outline-none', ABOVE_TOAST)}
              >
                {tab === 'home' && <HomeTab work={work} only={only} onRun={props.onRun} />}
                {tab === 'goals' && <GoalsTab work={work} />}
                {tab === 'schedule' && <ScheduleTab work={work} />}
                {tab === 'chats' && (
                  <ChatsTab
                    bots={bots}
                    work={work}
                    onRun={props.onRun}
                    shown={props.row.id}
                    shownRun={props.shownRun}
                  />
                )}
                {tab === 'connectors' && <ConnectorsTab work={work} />}
                {tab === 'dashboard' && <DashboardTab work={work} suggest={props.suggest} />}
              </Tabs.Content>
            </Tabs.Root>
          </>
        )}
      </OpenItemContext>
    </PanelBody>
  );
}

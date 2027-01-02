import type { Bot, ItemGroup } from '@mesa/core';
import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { Tabs } from 'radix-ui';
import { useRef, useState } from 'react';
import { CountPill } from '@/components/figures/CountPill';
import { ABOVE_TOAST } from '@/components/status/Toast';
import { PanelBody } from '@/features/sessions/pane/PanelBody';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { cn } from '@/lib/utils';
import { OpenItemContext } from '../activity/openItem';
import { botLabel } from '../botName';
import { TourCard } from '../tour/TourCard';
import { type TourStep, useBotsTourContext } from '../tour/useBotsTour';
import { type BotSession, type Bots, useBotsContext } from '../useBots';
import { ChatsTab, type OpenRun } from './chats/ChatsTab';
import { DashboardTab, type Suggest } from './DashboardTab';
import { GoalsTab } from './goals/GoalsTab';
import { HomeTab } from './home/HomeTab';
import { ItemSearch } from './ItemSearch';
import { ItemView } from './item/ItemView';
import { itemSteps } from './item/itemSteps';
import { PanelHeader } from './PanelHeader';
import { PausedBanner } from './PausedBanner';
import { PickItemsPanel } from './pick/PickItemsPanel';
import { BotSettings } from './settings/BotSettings';
import type { SettingsView } from './settings/pages';
import { useBotWork } from './useBotWork';

/** What takes the place of the tabs: an item, or the settings. */
type Over =
  | { item: string; among?: readonly string[] }
  | { settings: SettingsView; direct?: boolean };
export type BotTarget = Over | { tab: 'goals' };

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
  ['home', 'Home'],
  ['goals', 'Goals'],
  ['chats', 'Chats'],
  ['dashboard', 'Dashboard'],
] as const;
type TabId = (typeof TABS)[number][0];
/** The settings each step of the bots tour is about. */
const TOUR_PAGES: Partial<Record<TourStep, SettingsView>> = {
  schedule: 'schedule',
  slack: 'connectors',
  events: 'connectors',
};
const overOf = (asked: BotTarget | undefined, touring: TourStep | undefined): Over | undefined => {
  // A step of the tour shows its page, over an item asked for.
  const page = touring && TOUR_PAGES[touring];
  if (page) return { settings: page, direct: true };
  return touring || !asked || 'tab' in asked ? undefined : asked;
};

function Panel(props: BotPanelProps & { bots: Bots; bot: Bot }) {
  const { bots, bot, asked } = props;
  const touring = useBotsTourContext()?.stepOf(bot.name);
  const [over, setOver] = useState(overOf(asked, touring));
  const [tab, setTab] = useState<TabId>(asked && 'tab' in asked ? asked.tab : 'home');
  const [last, setLast] = useState({ asked, touring });
  if (last.asked !== asked || last.touring !== touring) {
    setLast({ asked, touring });
    if (asked && last.asked !== asked) {
      setOver(overOf(asked, undefined));
      if ('tab' in asked) setTab(asked.tab);
    }
    if (touring && last.touring !== touring) {
      setOver(overOf(undefined, touring));
      setTab('home');
    }
  }
  const sessions = bots.sessions.filter((each): each is BotSession => each.managed);
  const work = useBotWork(bot, sessions);
  const [only, setOnly] = useState<readonly ItemGroup[]>([]);
  // Kept while an item it found is open, to go back to.
  const [words, setWords] = useState<string>();
  const [picking, setPicking] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const { items } = work;
  const open = items && [items.needsYou, items.inProgress, items.findings ?? [], items.planned];
  const atHome = tab === 'home' && words === undefined;
  const find = () => {
    setOver(undefined);
    setPicking(false);
    setWords((current) => current ?? '');
    field.current?.select();
  };
  return (
    <PanelBody
      label={`${botLabel(bot.name)}'s panel`}
      className="@container"
      onKeyDown={(event) => {
        if (!pressed(event, FIXED_SHORTCUTS.findItem)) return;
        event.preventDefault();
        find();
      }}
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
      <OpenItemContext value={(item, among) => setOver({ item, among })}>
        {over && 'item' in over ? (
          <ItemView
            bots={bots}
            work={work}
            id={over.item}
            steps={itemSteps(
              over.among ?? [],
              (id) => id === over.item,
              (item) => setOver({ ...over, item }),
            )}
            onRun={props.onRun}
            onBack={() => setOver(undefined)}
          />
        ) : over ? (
          <BotSettings
            bots={bots}
            work={work}
            view={over.settings}
            direct={over.direct}
            onView={(settings) => setOver({ settings })}
            onLeave={() => setOver(undefined)}
          >
            <TourCard work={work} suggest={props.suggest} />
          </BotSettings>
        ) : (
          <>
            <PanelHeader
              bots={bots}
              work={work}
              only={atHome ? only : undefined}
              onOnly={setOnly}
              onSelect={
                atHome && !picking && (open?.flat().length ?? 0) > 1
                  ? () => setPicking(true)
                  : undefined
              }
              onSearch={find}
              onSettings={() => setOver({ settings: 'all' })}
            />
            <TourCard work={work} suggest={props.suggest} />
            {words !== undefined && (
              <ItemSearch
                name={bot.name}
                words={words}
                onWords={setWords}
                inputRef={field}
                onClose={() => {
                  // The keyboard stays in the panel, where its keys work.
                  field.current?.closest<HTMLElement>('[data-panel-body]')?.focus();
                  setWords(undefined);
                }}
              />
            )}
            <Tabs.Root
              hidden={words !== undefined}
              value={tab}
              onValueChange={(next) => {
                setTab(next as TabId);
                setPicking(false);
              }}
              className={cn('min-h-0 flex-1 flex-col', words === undefined && 'flex')}
            >
              <Tabs.List aria-label="Bot" className="flex shrink-0 gap-1 px-2.5 pb-1">
                {TABS.map(([id, name]) => (
                  <Tabs.Trigger
                    key={id}
                    value={id}
                    className="flex h-8 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-lg px-2.5 text-[13px] text-muted-foreground outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/80 focus-visible:ring-inset data-[state=active]:bg-picked data-[state=active]:font-medium data-[state=active]:text-foreground"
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
              <Tabs.Content
                value={tab}
                className={cn('min-h-0 flex-1 overflow-y-auto outline-none', ABOVE_TOAST)}
              >
                {tab === 'home' && picking && (
                  <PickItemsPanel work={work} only={only} onLeave={() => setPicking(false)} />
                )}
                {tab === 'home' && !picking && (
                  <HomeTab
                    work={work}
                    only={only}
                    onRun={props.onRun}
                    suggest={props.suggest}
                    onSchedule={() => setOver({ settings: 'schedule', direct: true })}
                  />
                )}
                {tab === 'goals' && <GoalsTab work={work} />}
                {tab === 'chats' && (
                  <ChatsTab
                    bots={bots}
                    work={work}
                    onRun={props.onRun}
                    shown={props.row.id}
                    shownRun={props.shownRun}
                  />
                )}
                {tab === 'dashboard' && <DashboardTab work={work} suggest={props.suggest} />}
              </Tabs.Content>
            </Tabs.Root>
          </>
        )}
      </OpenItemContext>
    </PanelBody>
  );
}

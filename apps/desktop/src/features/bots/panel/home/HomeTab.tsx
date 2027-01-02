import type { BotItem, ItemGroup } from '@mesa/core';
import type { ReactNode } from 'react';
import { CappedList } from '@/components/lists/CappedList';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { useScheduler } from '@/features/automations/scheduler/useScheduler';
import { useNow } from '@/lib/time/useNow';
import { ItemOrderContext } from '../../activity/openItem';
import { BotScheduler } from '../../BotScheduler';
import { atWork, botActivity, saysNow } from '../../botActivity';
import type { OpenRun } from '../chats/ChatsTab';
import type { Suggest } from '../DashboardTab';
import { settledProposals } from '../openWaits';
import { useBotLook } from '../useBotLook';
import type { BotWork } from '../useBotWork';
import { AdviceRows } from './AdviceRows';
import { AutomationLines } from './AutomationLines';
import { ClosedItems } from './ClosedItems';
import { homeItems, homeOrder } from './homeItems';
import { ItemRow } from './ItemRow';
import { NeedsYou } from './needs/NeedsYou';
import { SuggestionRows } from './SuggestionRows';
import { UsageLine } from './UsageLine';
import { WaitingRows } from './WaitingRows';
import { WorkingRow } from './WorkingRow';

/** How many recent sessions show before the rest is asked for. */
const RECENT = 5;
/** The items put aside, out of sight until they are asked for. */
const SNOOZED = 'Snoozed';

/**
 * The bot's work in folding groups, what waits on the person first, then what it costs and what it does by itself. `only` leaves the groups the person picked.
 */
export function HomeTab(props: {
  work: BotWork;
  only: readonly ItemGroup[];
  onRun?: OpenRun;
  suggest?: Suggest;
  onSchedule: () => void;
}) {
  const { work, only, onRun } = props;
  const now = useNow();
  const { detail, items, refresh } = work;
  const scheduler = useScheduler();
  const look = useBotLook(work.bot.name);
  const shows = (group: ItemGroup) => !only.length || only.includes(group);
  const paused = Boolean(work.bot.paused);
  const asking = work.advice.filter(({ state }) => state === 'waiting');
  const decided = work.advice.filter(
    (entry) => entry.state !== 'waiting' && !work.waits.advice.includes(entry),
  );
  const { home, chats, workers, threads, checks, rested } = botActivity(
    work.bot,
    work.sessions,
    now,
  );
  const active = [...(home ? [home] : []), ...chats, ...workers, ...threads].filter(atWork);
  const shownItems = homeItems(work, only);
  const { inProgress, findings, planned, snoozed } = shownItems;
  // An item running with no worker is done in the chat it came from, the Home but for a separate one.
  const on = ({ worker, state, chat }: BotItem) => {
    const own = state === 'running' ? (chat?.session ?? home?.id) : undefined;
    return active.find(({ id }) => id === (worker ?? own));
  };
  const shown = (items?.inProgress ?? []).map(on);
  // A bot may start work without adding an item for it.
  const working = active.filter((row) => !shown.includes(row));
  const rows = (list: readonly BotItem[]) => (
    <ul>
      {list.map((item) => (
        <ItemRow key={item.id} item={item} />
      ))}
    </ul>
  );
  const asks =
    work.waits.count || settledProposals(work.proposals, now).length || (work.improvements ? 1 : 0);
  /** The groups that hold something, in order. */
  const groups: [string, ReactNode][] = [];
  if (items && shows('needsYou') && asks)
    groups.push(['Needs you', <NeedsYou key="n" work={work} />]);
  if (items && !only.length && look.data?.suggestions.length)
    groups.push([
      'Suggestions',
      <SuggestionRows
        key="s"
        name={work.bot.name}
        suggestions={look.data.suggestions}
        suggest={props.suggest}
        onChanged={look.refresh}
      />,
    ]);
  if (items && !only.length && asking.length)
    groups.push(['Waiting for its answer', <AdviceRows key="a" entries={asking} work={work} />]);
  if (items && !only.length && decided.length)
    groups.push(['Decided', <AdviceRows key="d" entries={decided} work={work} />]);
  if ((items || work.failed) && (inProgress.length || working.length) && shows('inProgress'))
    groups.push([
      'In progress',
      <ul key="p">
        {inProgress.map((item) => (
          <ItemRow
            key={item.id}
            item={item}
            doing={item.state === 'queued' ? 'Awaiting delivery' : saysNow(on(item))}
          />
        ))}
        {working.map((row) => (
          <WorkingRow key={row.id} row={row} onRun={onRun} />
        ))}
      </ul>,
    ]);
  // What finished or rests stays in sight, unless an item already stands for it.
  const onItem = new Set(
    items &&
      [items.needsYou, items.inProgress, items.findings ?? [], items.planned, items.closed]
        .flat()
        .flatMap(({ worker, workers }) => [worker, ...workers.map(({ id }) => id)]),
  );
  const recentSessions = rested.filter(({ id }) => !onItem.has(id));
  if ((items || work.failed) && !only.length && recentSessions.length)
    groups.push([
      'Recent sessions',
      <CappedList
        key="recent"
        items={recentSessions}
        cap={RECENT}
        noun="sessions"
        render={(row) => <WorkingRow key={row.id} row={row} onRun={onRun} />}
      />,
    ]);
  const recent = checks.filter((row) => !active.includes(row));
  if (!only.length && recent.length)
    groups.push([
      'Latest checks',
      <ul key="checks">
        {recent.map((row) => (
          <WorkingRow key={row.id} row={row} onRun={onRun} />
        ))}
      </ul>,
    ]);
  if (findings.length)
    groups.push([
      'Findings',
      <div key="findings">
        <Muted size="xs">Reported for review. None of these starts work by itself.</Muted>
        {rows(findings)}
      </div>,
    ]);
  if (planned.length) groups.push(['Planned', rows(planned)]);
  if (snoozed.length) groups.push([SNOOZED, rows(snoozed)]);
  if (items?.closedCount && shows('closed'))
    groups.push(['Closed', <ClosedItems key="c" items={items} />]);
  return (
    <div className="space-y-4 px-4 pt-3 pb-4">
      <BotScheduler scheduler={scheduler} onInstalled={() => void refresh()} />
      {paused && !!detail?.waiting.length && (
        <FoldGroup name="Waiting for Resume">
          <WaitingRows waiting={detail.waiting} />
        </FoldGroup>
      )}
      {work.failed && (
        <RetryAlert
          title="Its items could not be read"
          message={work.failed}
          onRetry={() => void refresh()}
        />
      )}
      {!items && !work.failed && <Muted>Loading its work...</Muted>}
      <ItemOrderContext value={homeOrder(shownItems)}>
        {groups.map(([name, children]) => (
          <FoldGroup key={name} name={name} folded={name === SNOOZED}>
            {children}
          </FoldGroup>
        ))}
      </ItemOrderContext>
      {items && !groups.length && (
        <Muted>
          {only.length
            ? 'Nothing in the groups you picked.'
            : 'Nothing is happening now. Ask it in its chat.'}
        </Muted>
      )}
      {detail && <UsageLine bot={work.bot} />}
      {detail && !only.length && (
        <FoldGroup name="Automations">
          <AutomationLines bot={detail} onSchedule={props.onSchedule} />
        </FoldGroup>
      )}
    </div>
  );
}

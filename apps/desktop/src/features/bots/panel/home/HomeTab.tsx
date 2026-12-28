import type { BotItem, ItemGroup } from '@mesa/core';
import { doingNow } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { useScheduler } from '@/features/automations/scheduler/useScheduler';
import { useNow } from '@/lib/time/useNow';
import { BotScheduler } from '../../BotScheduler';
import { atWork, botActivity } from '../../botActivity';
import { settledProposals } from '../openWaits';
import type { BotWork } from '../useBotWork';
import { AdviceRows } from './AdviceRows';
import { ClosedItems } from './ClosedItems';
import { ItemRow } from './ItemRow';
import { NeedsYou } from './needs/NeedsYou';
import { UsageLine } from './UsageLine';
import { WaitingRows } from './WaitingRows';
import { WorkingRow } from './WorkingRow';

/**
 * The bot's work in folding groups, what waits on the person first, then what it costs. `only` leaves the groups the person picked.
 */
export function HomeTab({ work, only }: { work: BotWork; only: readonly ItemGroup[] }) {
  const now = useNow();
  const { detail, items, refresh } = work;
  const scheduler = useScheduler();
  const shows = (group: ItemGroup) => !only.length || only.includes(group);
  const paused = Boolean(work.bot.paused);
  const asking = work.advice.filter(({ state }) => state === 'waiting');
  const decided = work.advice.filter(
    (entry) => entry.state !== 'waiting' && !work.waits.advice.includes(entry),
  );
  const { home, workers, threads } = botActivity(work.bot, work.sessions, now);
  const onItems = new Set(
    items &&
      [items.needsYou, items.inProgress, items.planned, items.closed]
        .flat()
        .flatMap((item) => item.workers.map(({ id }) => id)),
  );
  // A bot may start work without adding an item for it.
  const atWorkNow = [...(home ? [home] : []), ...workers, ...threads].filter(atWork);
  const working = atWorkNow.filter((row) => !onItems.has(row.id));
  const doing = (item: BotItem) => {
    const row = atWorkNow.find(({ id }) => item.workers.some((worker) => worker.id === id));
    return row && doingNow(row);
  };
  const rows = (list: readonly BotItem[], others: typeof working = []) => (
    <ul>
      {list.map((item) => (
        <ItemRow key={item.id} item={item} doing={doing(item)} />
      ))}
      {others.map((row) => (
        <WorkingRow key={row.id} row={row} />
      ))}
    </ul>
  );
  const asks =
    work.waits.count || settledProposals(work.proposals, now).length || (work.improvements ? 1 : 0);
  /** The groups that hold something, in order. */
  const groups: [string, ReactNode][] = [];
  if (items && shows('needsYou') && asks)
    groups.push(['Needs you', <NeedsYou key="n" work={work} />]);
  if (items && !only.length && asking.length)
    groups.push(['Waiting for its answer', <AdviceRows key="a" entries={asking} work={work} />]);
  if (items && !only.length && decided.length)
    groups.push(['Decided', <AdviceRows key="d" entries={decided} work={work} />]);
  if (items && (items.inProgress.length || working.length) && shows('inProgress'))
    groups.push(['In progress', rows(items.inProgress, working)]);
  if (items?.planned.length && shows('planned')) groups.push(['Planned', rows(items.planned)]);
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
      {groups.map(([name, children]) => (
        <FoldGroup key={name} name={name}>
          {children}
        </FoldGroup>
      ))}
      {items && !groups.length && (
        <Muted>
          {only.length
            ? 'Nothing in the groups you picked.'
            : 'Nothing is happening now. Ask it in its chat.'}
        </Muted>
      )}
      {detail && <UsageLine bot={work.bot} />}
    </div>
  );
}

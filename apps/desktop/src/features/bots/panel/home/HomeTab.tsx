import type { BotItem, ItemGroup } from '@mesa/core';
import type { ReactNode } from 'react';
import { FoldGroup } from '@/components/FoldGroup';
import { Muted } from '@/components/Muted';
import { RetryAlert } from '@/components/RetryAlert';
import { SchedulerStep } from '@/features/automations/SchedulerStep';
import { useScheduler } from '@/features/automations/useScheduler';
import { settledProposals } from '../openWaits';
import type { BotWork } from '../useBotWork';
import { AdviceRows } from './AdviceRows';
import { AutomationRows } from './AutomationRows';
import { ClosedItems } from './ClosedItems';
import { ItemRow } from './ItemRow';
import { NeedsYou } from './NeedsYou';
import { ProactiveRows } from './ProactiveRows';
import { UsageLine } from './UsageLine';
import { WaitingRows } from './WaitingRows';

/**
 * The bot's work in folding groups, what waits on the person first, then how it wakes by itself
 * and what it costs. `only` leaves the groups the person picked.
 */
export function HomeTab({ work, only }: { work: BotWork; only: readonly ItemGroup[] }) {
  const { detail, items, refresh } = work;
  const scheduler = useScheduler();
  const shows = (group: ItemGroup) => !only.length || only.includes(group);
  const paused = Boolean(work.bot.paused);
  const asking = work.advice.filter(({ state }) => state === 'waiting');
  const decided = work.advice.filter(
    (entry) => entry.state !== 'waiting' && !work.waits.advice.includes(entry),
  );
  const rows = (list: readonly BotItem[]) => (
    <ul>
      {list.map((item) => (
        <ItemRow key={item.id} item={item} />
      ))}
    </ul>
  );
  const asks = work.waits.count + settledProposals(work.proposals, Date.now()).length;
  /** The groups that hold something, in order. */
  const groups: [string, ReactNode][] = [];
  if (items && shows('needsYou') && asks)
    groups.push(['Needs you', <NeedsYou key="n" work={work} />]);
  if (items && !only.length && asking.length)
    groups.push(['Waiting for its answer', <AdviceRows key="a" entries={asking} work={work} />]);
  if (items && !only.length && decided.length)
    groups.push(['Decided', <AdviceRows key="d" entries={decided} work={work} />]);
  if (items?.inProgress.length && shows('inProgress'))
    groups.push(['In progress', rows(items.inProgress)]);
  if (items?.planned.length && shows('planned')) groups.push(['Planned', rows(items.planned)]);
  if (items?.closedCount && shows('closed'))
    groups.push(['Closed', <ClosedItems key="c" items={items} />]);
  return (
    <div className="space-y-4 px-4 pt-3 pb-4">
      <SchedulerStep scheduler={scheduler} onInstalled={() => void refresh()} />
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
          {only.length ? 'Nothing in the groups you picked.' : 'No work yet. Ask it in its chat.'}
        </Muted>
      )}
      {detail && (
        <>
          <div className={paused ? 'space-y-4 opacity-60' : 'space-y-4'}>
            <ProactiveRows bot={detail} scheduler={scheduler} onChanged={refresh} />
            <AutomationRows bot={detail} scheduler={scheduler} onChanged={refresh} />
          </div>
          <UsageLine bot={work.bot} />
        </>
      )}
    </div>
  );
}

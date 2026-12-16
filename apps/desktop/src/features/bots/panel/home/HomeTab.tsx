import type { ItemGroup } from '@mesa/core';
import { FoldGroup } from '@/components/FoldGroup';
import { Muted } from '@/components/Muted';
import { RetryAlert } from '@/components/RetryAlert';
import type { BotWork } from '../useBotWork';
import { AdviceRows } from './AdviceRows';
import { AutomationRows } from './AutomationRows';
import { ClosedItems } from './ClosedItems';
import { ItemRow } from './ItemRow';
import { NeedsYou } from './NeedsYou';
import { ProactiveRows } from './ProactiveRows';
import { UsageLine } from './UsageLine';
import { WaitingRows } from './WaitingRows';

/** Home's groups, in order, by what they hold. */
export const HOME_GROUPS: readonly (readonly [ItemGroup, string])[] = [
  ['needsYou', 'Needs you'],
  ['inProgress', 'In progress'],
  ['planned', 'Planned'],
  ['closed', 'Closed'],
];

/**
 * The bot's work in folding groups, what waits on the person first, then how it wakes by itself
 * and what it costs. `only` leaves the groups the person picked.
 */
export function HomeTab({ work, only }: { work: BotWork; only: readonly ItemGroup[] }) {
  const { detail, items, refresh } = work;
  const shows = (group: ItemGroup) => !only.length || only.includes(group);
  const paused = Boolean(work.bot.paused);
  const asking = work.advice.filter(({ state }) => state === 'waiting');
  const decided = work.advice.filter(
    (entry) => entry.state !== 'waiting' && !work.waits.advice.includes(entry),
  );
  return (
    <div className="space-y-4 p-4">
      {paused && !!detail?.waiting.length && (
        <FoldGroup name="Waiting for Resume" count={detail.waiting.length}>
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
      {items && (
        <div className="space-y-2.5">
          {shows('needsYou') && (
            <FoldGroup name="Needs you" count={work.waits.count}>
              <NeedsYou work={work} />
            </FoldGroup>
          )}
          {!only.length && asking.length > 0 && (
            <FoldGroup name="Waiting for its answer" count={asking.length}>
              <AdviceRows entries={asking} work={work} />
            </FoldGroup>
          )}
          {!only.length && decided.length > 0 && (
            <FoldGroup name="Decided" count={decided.length}>
              <AdviceRows entries={decided} work={work} />
            </FoldGroup>
          )}
          {(['inProgress', 'planned'] as const).filter(shows).map((group) => (
            <FoldGroup
              key={group}
              name={group === 'planned' ? 'Planned' : 'In progress'}
              count={items[group].length}
              folded={group === 'planned'}
            >
              <ul>
                {items[group].map((item) => (
                  <ItemRow key={item.id} item={item} />
                ))}
              </ul>
            </FoldGroup>
          ))}
          {shows('closed') && (
            <FoldGroup name="Closed" count={items.closedCount} folded>
              <ClosedItems items={items} />
            </FoldGroup>
          )}
        </div>
      )}
      {detail && (
        <div className="space-y-4 border-t pt-4">
          <div className={paused ? 'space-y-4 opacity-60' : 'space-y-4'}>
            <ProactiveRows bot={detail} onChanged={refresh} />
            <AutomationRows bot={detail} onChanged={refresh} />
          </div>
          <UsageLine bot={work.bot} />
        </div>
      )}
    </div>
  );
}

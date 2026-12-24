import type { Bot } from '@mesa/core';
import { money, relativeAgo, usd } from '@mesa/core/browser';
import { CircleDollarSign } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ToneProgress } from '@/components/figures/ToneProgress';
import { Muted } from '@/components/text/Muted';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { useCommand } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { HomeRow, RowValue } from './HomeRow';

type Days = 1 | 7 | 30;
const spentOf = (spent: number | null, budget: number) =>
  budget ? `${money(spent)} of ${usd(budget, 2)}` : money(spent);

/** What the bot cost this week, in one line that opens its usage card. */
export function UsageLine({ bot }: { bot: Bot }) {
  return (
    <Popover>
      <PopoverTrigger asChild>
        <HomeRow
          mark={<CircleDollarSign aria-hidden className="text-muted-foreground" />}
          title="Usage"
        >
          <RowValue className="tabular-nums">
            {bot.cost7dUsd === null
              ? 'No price for its model'
              : `${spentOf(bot.cost7dUsd ?? null, bot.budgetUsdPerWeek)} this week`}
          </RowValue>
        </HomeRow>
      </PopoverTrigger>
      <PopoverContent align="end" aria-label="Usage" className="w-84 max-w-[calc(100vw-2rem)]">
        <UsageCard bot={bot} />
      </PopoverContent>
    </Popover>
  );
}

const count = (tokens: number | null) =>
  tokens === null
    ? 'Unknown'
    : tokens.toLocaleString(undefined, { notation: 'compact', maximumFractionDigits: 1 });

/** Today, 7 days or 30 days of a bot: its estimated cost, its tokens, and which models took them. */
function UsageCard({ bot }: { bot: Bot }) {
  const now = useNow();
  const [days, setDays] = useState<Days>(7);
  const { data, error } = useCommand('bots.usage', { name: bot.name, days });
  const budget = bot.budgetUsdPerWeek;
  const cost = data?.estimatedCostUsd ?? null;
  const share = days === 7 && budget && cost !== null ? cost / budget : undefined;
  const cache =
    data && (data.cacheRead !== null || data.cacheWrite !== null)
      ? (data.cacheRead ?? 0) + (data.cacheWrite ?? 0)
      : null;
  return (
    <div className="space-y-3 text-sm">
      <SegmentedControl<Days>
        label="Period"
        wide
        options={[
          [1, 'Today'],
          [7, '7 days'],
          [30, '30 days'],
        ]}
        value={days}
        onChange={setDays}
      />
      {error && (
        <p role="alert" className="text-destructive">
          {error.message}
        </p>
      )}
      {data?.days === days ? (
        <>
          <p>
            <span className="font-semibold text-lg tabular-nums">
              {days === 7 ? spentOf(cost, budget) : money(cost)}
            </span>{' '}
            <span className="text-muted-foreground text-xs">
              {days === 7 && budget ? 'a week, estimated' : 'estimated'}
            </span>
          </p>
          {share !== undefined && (
            <ToneProgress
              tone={share >= 1 ? 'red' : share >= 0.8 ? 'amber' : 'normal'}
              value={Math.min(100, share * 100)}
              aria-label="Weekly budget spent"
            />
          )}
          {data.excluded > 0 && (
            <Muted size="xs">
              {cost === null
                ? 'Its tokens are counted, but Mesa has no price for its model. Set one in its config, under usage.prices.'
                : 'Leaves out what could not be priced, so it may be more.'}
            </Muted>
          )}
          <dl className="grid grid-cols-4 gap-2 text-xs">
            {(
              [
                ['Input', count(data.input)],
                ['Output', count(data.output)],
                ['Cache', count(cache)],
                ['Turns', String(data.turns)],
              ] as const
            ).map(([name, value]) => (
              <div key={name}>
                <dt className="text-muted-foreground">{name}</dt>
                <dd className="font-medium text-sm tabular-nums">{value}</dd>
              </div>
            ))}
          </dl>
          {data.models.length > 0 && (
            <ul aria-label="Cost by model" className="space-y-1 border-t pt-2.5 text-xs">
              {data.models.map(({ model, totals }) => (
                <li key={model} className="flex justify-between gap-3">
                  <span className="truncate">{model}</span>
                  <span className="tabular-nums">{money(totals.estimatedCostUsd)}</span>
                </li>
              ))}
            </ul>
          )}
          <Muted size="xs">
            {data.lastUsed ? `Last used ${relativeAgo(data.lastUsed, now)}` : 'Not used yet'}
          </Muted>
        </>
      ) : (
        !error && <Muted>Reading its usage...</Muted>
      )}
    </div>
  );
}

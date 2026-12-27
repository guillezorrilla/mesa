import type { UsageReport } from '@mesa/core';
import { money } from '@mesa/core/browser';
import { useId, useRef, useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Muted } from '@/components/text/Muted';
import { cn } from '@/lib/utils';
import { compact, dayLabel, modelKey, seriesColor } from './format';

type Day = UsageReport['daily'][number];
type Series = { key: string; label: string; color: string; value: (day: Day) => number };
export type ChartMode = 'cost' | 'tokens';
export type ChartDays = 7 | 30 | 90;

const TOKEN_SERIES: Series[] = (
  [
    ['input', 'Input'],
    ['output', 'Output'],
    ['cacheWrite', 'Cache Write'],
    ['cacheRead', 'Cache Read'],
  ] as const
).map(([field, label], index) => ({
  key: field,
  label,
  color: seriesColor(index),
  value: (day) => day.totals[field] ?? 0,
}));

/** Keep the 90-day model order so switching ranges preserves each colour. */
function costSeries(report: UsageReport): Series[] {
  return report.breakdown.map((row, index) => ({
    key: modelKey(row),
    label: row.model,
    color: seriesColor(index),
    value: (day) =>
      day.models.find((item) => item.agent === row.agent && item.model === row.model)?.totals
        .estimatedCostUsd ?? 0,
  }));
}

/** The daily stacked bars: cost by model or tokens by kind, with a tooltip per day. */
export function UsageChart(props: {
  report: UsageReport;
  days: ChartDays;
  mode: ChartMode;
  onDays: (days: ChartDays) => void;
  onMode: (mode: ChartMode) => void;
}) {
  const tooltipId = useId();
  const tooltip = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState<number>();
  const range = props.report.daily.slice(-props.days);
  const format = props.mode === 'cost' ? money : compact;
  const all = props.mode === 'cost' ? costSeries(props.report) : TOKEN_SERIES;
  const series = all.filter((line) => range.some((day) => line.value(day) > 0));
  const stack = (day: Day) => series.reduce((sum, line) => sum + line.value(day), 0);
  const total = range.reduce((sum, day) => sum + stack(day), 0);
  // ponytail: a 4% headroom over the tallest bar, not "nice" round ticks.
  const top = Math.max(...range.map(stack), 0) * 1.04 || 1;
  const every = props.days === 7 ? 1 : props.days === 30 ? 5 : 15;
  const shown = hover === undefined ? undefined : range[hover];
  return (
    <section className="rounded-lg border bg-background p-4" aria-label="Daily usage chart">
      <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
        <div>
          <SectionLabel>Daily {props.mode === 'cost' ? 'cost' : 'tokens'}</SectionLabel>
          <Muted className="mt-0.5">
            {format(total)} over {props.days} days
          </Muted>
        </div>
        <div className="flex gap-2">
          <SegmentedControl
            label="Chart measure"
            value={props.mode}
            options={[
              ['cost', 'Cost'],
              ['tokens', 'Tokens'],
            ]}
            onChange={props.onMode}
          />
          <SegmentedControl
            label="Chart range"
            value={props.days}
            options={[
              [7, '7d'],
              [30, '30d'],
              [90, '90d'],
            ]}
            onChange={props.onDays}
          />
        </div>
      </div>
      <ul className="mb-3 flex flex-wrap gap-x-4 gap-y-1" aria-label="Legend">
        {series.map((line) => (
          <li
            key={line.key}
            className="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground [overflow-wrap:anywhere]"
          >
            <span className="size-2 shrink-0 rounded-full" style={{ background: line.color }} />
            {line.label}
          </li>
        ))}
      </ul>
      <div className="relative grid h-48 grid-cols-[3.5rem_minmax(0,1fr)] grid-rows-[minmax(0,1fr)_1.25rem]">
        <div className="relative">
          {[4, 3, 2, 1, 0].map((step) => (
            <span
              key={step}
              className="absolute right-2 -translate-y-1/2 text-xs text-muted-foreground"
              style={{ top: `${100 - step * 25}%` }}
            >
              {format((top * step) / 4)}
            </span>
          ))}
        </div>
        <fieldset
          aria-label="Daily bars"
          className="relative flex min-w-0 items-end"
          onMouseLeave={() => setHover(undefined)}
        >
          {[4, 3, 2, 1, 0].map((step) => (
            <span
              key={step}
              aria-hidden
              className="absolute inset-x-0 border-t border-dashed border-border"
              style={{ top: `${100 - step * 25}%` }}
            />
          ))}
          {range.map((day, index) => (
            <button
              key={day.day}
              type="button"
              aria-label={`${dayLabel(day.day)}: ${format(stack(day))}`}
              className={cn(
                'relative z-10 flex h-full flex-1 flex-col-reverse items-center outline-none',
                hover === index && 'bg-accent/40',
              )}
              onMouseEnter={() => setHover(index)}
              onFocus={() => setHover(index)}
              aria-describedby={hover === index ? tooltipId : undefined}
              onKeyDown={(event) => {
                if (hover !== index) return;
                if (event.key === 'Escape') {
                  event.stopPropagation();
                  setHover(undefined);
                } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
                  event.preventDefault();
                  tooltip.current?.scrollBy(0, event.key === 'ArrowDown' ? 40 : -40);
                }
              }}
              onBlur={() => setHover(undefined)}
            >
              {series.map((line) =>
                line.value(day) > 0 ? (
                  <span
                    key={line.key}
                    className="w-3/5 max-w-6 last:rounded-t-[4px]"
                    style={{
                      background: line.color,
                      height: `${(line.value(day) / top) * 100}%`,
                    }}
                  />
                ) : null,
              )}
            </button>
          ))}
          {shown && hover !== undefined && (
            <div
              key={shown.day}
              ref={tooltip}
              id={tooltipId}
              role="tooltip"
              className="absolute top-2 z-20 max-h-40 min-w-40 max-w-1/2 overflow-y-auto overscroll-contain rounded-lg border bg-popover px-3 py-2 shadow-xl"
              style={
                hover >= range.length / 2
                  ? { right: `${((range.length - hover) / range.length) * 100}%` }
                  : { left: `${((hover + 1) / range.length) * 100}%` }
              }
            >
              <Muted size="xs" className="mb-1.5">
                {dayLabel(shown.day)}
              </Muted>
              {!stack(shown) && <p className="text-xs">No usage</p>}
              {series
                .filter((line) => line.value(shown) > 0)
                .map((line) => (
                  <p key={line.key} className="flex items-center gap-2 py-0.5 text-xs">
                    <span
                      className="size-2 shrink-0 rounded-full"
                      style={{ background: line.color }}
                    />
                    <span className="min-w-0 flex-1 text-muted-foreground [overflow-wrap:anywhere]">
                      {line.label}
                    </span>
                    <span className="font-medium">{format(line.value(shown))}</span>
                  </p>
                ))}
              {series.filter((line) => line.value(shown) > 0).length > 1 && (
                <p className="mt-1 flex items-center gap-2 border-t pt-1 text-xs">
                  <span className="flex-1 text-muted-foreground">Total</span>
                  <span className="font-semibold">{format(stack(shown))}</span>
                </p>
              )}
            </div>
          )}
        </fieldset>
        <span />
        <div className="relative">
          {range.map((day, index) =>
            index % every === 0 ? (
              <span
                key={day.day}
                className="absolute top-1 -translate-x-1/2 text-xs whitespace-nowrap text-muted-foreground"
                style={{ left: `${((index + 0.5) / range.length) * 100}%` }}
              >
                {dayLabel(day.day, false)}
              </span>
            ) : null,
          )}
        </div>
      </div>
    </section>
  );
}

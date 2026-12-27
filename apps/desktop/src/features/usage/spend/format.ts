import type { UsageBreakdown, UsageTotals } from '@mesa/core';

/** 207.4k, 1.2M: token counts, short. */
export const compact = (value: number | null) =>
  value === null
    ? 'Unknown'
    : value >= 1e6
      ? `${(value / 1e6).toFixed(1)}M`
      : value >= 1e3
        ? `${(value / 1e3).toFixed(1)}k`
        : String(value);

/** Every token a provider counted, cache included; unknown when any part is. */
export const allTokens = (totals: UsageTotals) =>
  totals.input === null ||
  totals.output === null ||
  totals.cacheRead === null ||
  totals.cacheWrite === null
    ? null
    : totals.input + totals.output + totals.cacheRead + totals.cacheWrite;

/** The token kinds a row used; a kind it never touched is left out. */
export const tokenLine = (totals: UsageTotals) =>
  (
    [
      ['input', 'in'],
      ['output', 'out'],
      ['cacheWrite', 'cache-w'],
      ['cacheRead', 'cache-r'],
    ] as const
  )
    .filter(([field]) => totals[field] !== 0)
    .map(([field, label]) => `${compact(totals[field])} ${label}`)
    .join(' / ');

/** A model row that counted any tokens; an all-zero one (such as `<synthetic>`) is noise. */
export const counted = (row: UsageBreakdown[number]) => allTokens(row.totals) !== 0;

/** A day key (2026-09-26) as "Sat, Sep 26", read in UTC so it never shifts a day. */
export const dayLabel = (day: string, weekday = true) =>
  new Date(`${day}T00:00:00Z`).toLocaleDateString('en-US', {
    ...(weekday ? { weekday: 'short' } : {}),
    month: 'short',
    day: 'numeric',
    timeZone: 'UTC',
  });

export const modelKey = (row: UsageBreakdown[number]) => `${row.agent}:${row.model}`;

/** Keep the theme palette, then space additional hues by the golden angle. */
export const seriesColor = (index: number) =>
  index < 8 ? `var(--series-${index + 1})` : `oklch(65% 0.15 ${(index * 137.508) % 360})`;

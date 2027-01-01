import type { BotMemory, MemoryChange } from '@mesa/core';
import { nextAt, stamp } from '../../when';

/** A line's day, with its year once that is not this one. */
export function lineDay(date: string) {
  // At noon, as a bare date is midnight in UTC, which is the day before in the west.
  const day = new Date(`${date}T12:00:00`);
  const thisYear = day.getFullYear() === new Date().getFullYear();
  return day.toLocaleDateString([], {
    month: 'short',
    day: 'numeric',
    ...(thisYear ? {} : { year: 'numeric' }),
  });
}

/** What a line says, without the date it starts with. */
export const factOf = (line: string) => line.replace(/^\d{4}-\d{2}-\d{2}: /, '');

const plural = (count: number) => (count === 1 ? 'line' : 'lines');

/** What a tidy-up did, in a sentence. */
export function tidied({ summary }: MemoryChange) {
  if (!summary) return '';
  const { learned, merged, replaced, moved } = summary;
  const parts = [
    learned > 0 && `${learned} new`,
    merged > 0 && `${merged} ${plural(merged)} merged`,
    replaced > 0 && `${replaced} replaced`,
    moved > 0 && `${moved} moved to the archive`,
  ];
  return parts.filter(Boolean).join(', ');
}

const SKIPPED: Record<string, string> = {
  paused: 'it was paused',
  busy: 'it was busy',
  budget: 'it had spent its weekly budget',
  unchanged: 'nothing was added since the last time',
};

/** How the last tidy-up went, and when the next is. */
export function upkeepWords({ upkeep, changes }: BotMemory, now: number) {
  const { last, next } = upkeep;
  const words: string[] = [];
  if (last) {
    const at = stamp(last.at, now);
    const change = changes.find(({ id }) => id === last.change);
    if (last.outcome === 'tidied')
      words.push(`Tidied ${at}${change ? `: ${tidied(change)}` : ''}.`);
    if (last.outcome === 'nothing') words.push(`Looked at ${at}: nothing to tidy.`);
    if (last.outcome === 'skipped')
      words.push(`Skipped ${at}: ${SKIPPED[last.reason ?? ''] ?? last.reason}.`);
  }
  if (next) words.push(`Next ${nextAt(next, now)}.`);
  return words.join(' ');
}

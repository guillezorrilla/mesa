import { nextAt, stamp } from '../lib/when.js';
import type { BotMemory, MemoryChange } from './memory.js';

// What a bot's memory says of itself, the same on the desktop and the phone. Pure.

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
export function tidied({ summary }: Pick<MemoryChange, 'summary'>) {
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

/** Why the last tidy-up did not happen, when it failed. */
export const upkeepFailure = ({ last }: Pick<BotMemory['upkeep'], 'last'>, now: number) =>
  last?.outcome === 'failed' ? `Could not tidy, ${stamp(last.at, now)}: ${last.reason}` : undefined;

/** How the last tidy-up went, and when the next is. */
export function upkeepWords(
  {
    upkeep,
    changes,
  }: {
    upkeep: Pick<BotMemory['upkeep'], 'last' | 'next'>;
    changes: readonly Pick<MemoryChange, 'id' | 'summary'>[];
  },
  now: number,
) {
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

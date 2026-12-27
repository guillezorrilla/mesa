import type { LineEvent } from '../../mac/callLog';

import { isAnswer } from './connectionText';

/** The usual (median) time of the calls the Mac answered, in ms; undefined before the first. */
export function usualTime(events: readonly LineEvent[]): number | undefined {
  const times = events
    .flatMap((event) => (isAnswer(event) ? [event.ms] : []))
    .sort((a, b) => a - b);
  const [low, high] = [times[(times.length - 1) >> 1], times[times.length >> 1]];
  return low === undefined || high === undefined ? undefined : Math.round((low + high) / 2);
}

/** A call's time as its number and its unit: 42 ms, 1.3 s. */
export const timeParts = (ms: number): [string, string] =>
  ms < 1000 ? [String(ms), 'ms'] : [(ms / 1000).toFixed(1), 's'];

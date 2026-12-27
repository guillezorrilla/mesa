import type { MacPath } from '@mesa/core/phone';
import type { LineEvent, LoggedCall } from '../../mac/callLog';
import { macPathText } from '../../mac/macPathText';
import { LOST } from './connectionText';
import { timeParts, usualTime } from './usualTime';

const OUTCOMES: Record<LoggedCall['outcome'], string> = {
  answered: 'answered',
  failed: 'the Mac answered with an error',
  local: 'the call failed on the phone',
  timeout: 'no answer in time',
  lost: 'part of the answer was lost',
};

const lineOf = (event: LineEvent) =>
  event.kind === 'call'
    ? [
        new Date(event.at).toISOString(),
        event.method,
        `${event.ms} ms`,
        macPathText(event.path).label,
        OUTCOMES[event.outcome],
      ].join('  ')
    : `${new Date(event.at).toISOString()}  Dialed again: ${LOST[event.lost]}${event.times > 1 ? `, ${event.times} times` : ''}`;

/** The newest calls as plain text for a bug report, which names no Mac: one line each. */
export function callsText(path: MacPath, events: readonly LineEvent[]): string {
  const usual = usualTime(events);
  return [
    `Path: ${macPathText(path).label}`,
    `Usual time of a call: ${usual === undefined ? 'none yet' : timeParts(usual).join(' ')}`,
    'Newest calls first:',
    ...events.map(lineOf),
  ].join('\n');
}

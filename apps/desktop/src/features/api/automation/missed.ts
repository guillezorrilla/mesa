import type { ApiMonitorRun } from '@mesa/core/browser';

/** What a gap in the checks was. Mesa cannot tell a sleep from a stopped runner. */
export const missedLine = ({ runs, from }: NonNullable<ApiMonitorRun['gap']>) =>
  `Missed ${runs} ${runs === 1 ? 'check' : 'checks'} from ${new Date(from).toLocaleString()}. This Mac was asleep or off, or nothing was running the monitor. Missed checks are not repeated.`;

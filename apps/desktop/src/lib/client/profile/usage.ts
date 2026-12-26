import type { PlanLimitsReport, ResetOutcome, UsageReport, WeeklyRewind } from '@mesa/core';
import { command, commandWith } from '../spec';

/** Usage commands: token use and cost, plan limits, and the weekly rewind. */
export const usageCommands = {
  // The first read of a long history goes through every transcript, and saves only at its end.
  'usage.list': {
    ...commandWith<{ session?: string }, UsageReport>(({ session }) => [
      'usage',
      ...(session ? ['--session', session] : []),
    ]),
    limitMs: 600_000,
  },
  'usage.limits': command<PlanLimitsReport>('usage', 'limits'),
  /** Asks every agent's provider again first (`--refresh`). */
  'usage.limitsRefresh': command<PlanLimitsReport>('usage', 'limits', '--refresh'),
  /** Asks the providers whose last check is over 5 minutes old (ADR-0038). */
  'usage.limitsPoll': command<PlanLimitsReport>('usage', 'limits', '--poll'),
  /** Spends one Codex reset credit; the app has confirmed first. */
  'usage.reset': command<ResetOutcome>('usage', 'reset', 'codex', '--yes'),
  'rewind.week': { ...command<WeeklyRewind>('rewind'), limitMs: 600_000 },
};

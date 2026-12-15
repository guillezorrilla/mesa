import type { PlanLimitsReport, UsageReport, WeeklyRewind } from '@mesa/core';
import { command, commandWith } from './spec';

/** Usage commands: token use and cost, plan limits, and the weekly rewind. */
export const usageCommands = {
  'usage.list': commandWith<{ session?: string }, UsageReport>(({ session }) => [
    'usage',
    ...(session ? ['--session', session] : []),
  ]),
  'usage.limits': command<PlanLimitsReport>('usage', 'limits'),
  /** Reads Claude Code and Antigravity again first (`--refresh`). */
  'usage.limitsRefresh': command<PlanLimitsReport>('usage', 'limits', '--refresh'),
  'rewind.week': command<WeeklyRewind>('rewind'),
};

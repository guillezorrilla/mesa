import type { BotGoalState } from '@mesa/core';
import { CircleCheck, CirclePause, CirclePlay, type LucideIcon, RotateCcw } from 'lucide-react';
import type { GoalMove } from '@/lib/client/bots/botWork';

const PAUSE: [GoalMove, string, LucideIcon] = ['pause', 'Pause', CirclePause];
const RESUME: [GoalMove, string, LucideIcon] = ['resume', 'Resume', CirclePlay];
const DONE: [GoalMove, string, LucideIcon] = ['done', 'Mark as finished', CircleCheck];
const REOPEN: [GoalMove, string, LucideIcon] = ['reopen', 'Reopen', RotateCcw];

/** Where a goal or a milestone can go from where it is, the likeliest first. */
export const MOVES: Record<BotGoalState, [GoalMove, string, LucideIcon][]> = {
  active: [PAUSE, DONE],
  paused: [RESUME, DONE],
  done: [REOPEN],
};

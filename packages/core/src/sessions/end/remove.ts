import type { TakenOver } from '../record/holders.js';

/** What `mesa rm` took away: always the record, the rest when there was one to remove. */
export type Removed = {
  id: string;
  project: string;
  record: true;
  /** Its hook log, `sessions/events/<id>.jsonl`. */
  events: boolean;
  /** Its output log, `sessions/logs/<id>.log`. */
  outputLog: boolean;
  /** A skill run's result, `sessions/runs/<id>.json` (CONTEXT.md, Skill run). */
  runOutput: boolean;
  /** Its tmux window, live under `force`, or left dead. */
  window: boolean;
  worktree?: string;
  branch?: string;
  /** Each additional project's worktree and branch it removed (CONTEXT.md, Additional project). */
  additional?: { project: string; worktree?: string; branch?: string }[];
  /** Each worktree, with its branch, it was asked to remove that a newer session holds now, so stays. */
  kept?: TakenOver[];
};

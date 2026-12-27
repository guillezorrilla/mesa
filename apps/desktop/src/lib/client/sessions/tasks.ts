import type { SessionRecord, Task } from '@mesa/core';
import { commandWith, type Recorded } from '../spec';

/** Task commands (CONTEXT.md, Task): a coordinator's tasks, and starting a ready one. */
export const tasksCommands = {
  'tasks.pins': commandWith<
    { id: string; pin?: string; unpin?: string },
    {
      project: string;
      choices?: string[];
      warning?: string;
      pins: { path: string; text?: string; warning?: string }[];
    }
  >(({ id, pin, unpin }) => [
    'tasks',
    'pins',
    ...(pin ? ['--pin', pin] : []),
    ...(unpin ? ['--unpin', unpin] : []),
    '--',
    id,
  ]),
  'tasks.list': commandWith<{ coordinator: string }, { tasks: Task[] }>(({ coordinator }) => [
    'tasks',
    '--full',
    '--coordinator',
    coordinator,
  ]),
  // The same start as `mesa worker <project> --task <id>`, the coordinator as its parent;
  // `reuse` starts it in the worktree its last worker left (Retry here).
  'tasks.start': commandWith<
    { id: string; project: string; parent: string; reuse?: boolean },
    Recorded<{ task: Task; worker: SessionRecord; reused?: string }>
  >(({ id, project, parent, reuse }) => [
    'worker',
    '--full',
    '--task',
    id,
    '--parent',
    parent,
    ...(reuse ? ['--reuse'] : []),
    '--',
    project,
  ]),
  /** A failed or cancelled task back to ready, its attempt kept. */
  'tasks.retry': commandWith<{ id: string }, Task>(({ id }) => ['tasks', 'retry', '--', id]),
  /** More work for a worker in any state, as a task its next report settles. */
  'tasks.follow': commandWith<
    { worker: string; text: string },
    {
      task: string;
      worker: string;
      delivery: 'typed' | 'queued' | 'woke' | 'resumed' | 'interrupted';
      warning?: string;
    }
  >(({ worker, text }) => ['worker', '--follow', worker, '--', text]),
  /** A worker kept awake after it reports. */
  'tasks.keepAwake': commandWith<{ worker: string }, { session: string; keepAwake: true }>(
    ({ worker }) => ['worker', '--keep-awake', worker],
  ),
};

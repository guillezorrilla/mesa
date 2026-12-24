import type {
  StalePreview,
  StaleRemoved,
  StaleWorktrees,
  Sweep,
  SweepPreview,
  WorktreeAction,
  WorktreeDetails,
  WorktreePreview,
  WorktreeProgress,
  WorktreeRow,
} from '@mesa/core';
import { command, commandWith, type Recorded } from '../spec';

/** Worktree commands: a project's linked worktrees and their actions. */
export const worktreesCommands = {
  /** With `sizes`, each row's size on disk too, which takes seconds over a large checkout. */
  'worktrees.list': commandWith<
    { project: string; sizes?: boolean },
    (WorktreeRow & WorktreeDetails)[]
  >(({ project, sizes }) => ['worktrees', 'list', ...(sizes ? ['--sizes'] : []), '--', project]),
  /** What a remove, recycle, trash, or cleanup would touch, with the token its apply needs. */
  'worktrees.preview': commandWith<
    { project: string; action: WorktreeAction; path?: string },
    WorktreePreview
  >(({ project, action, path }) => [
    'worktrees',
    'preview',
    `--action=${action}`,
    '--',
    project,
    ...(path ? [path] : []),
  ]),
  'worktrees.apply': commandWith<
    {
      project: string;
      action: WorktreeAction;
      token: string;
      path?: string;
      force?: boolean;
      deleteBranch?: boolean;
    },
    Recorded<{
      action: WorktreeAction;
      paths: string[];
      branch?: string;
      base?: string;
      fetchFailed?: boolean;
      branchKept?: string;
      remaining?: string[];
    }>
  >(({ project, action, token, path, force, deleteBranch }) => [
    'worktrees',
    'apply',
    `--action=${action}`,
    `--token=${token}`,
    ...(force ? ['--force'] : []),
    ...(deleteBranch ? ['--delete-branch'] : []),
    '--',
    project,
    ...(path ? [path] : []),
  ]),
  /** The finished worktrees, those `idle` days or more when given, each with why and what removing it frees. */
  'worktrees.stale': commandWith<{ project: string; idle?: number }, StaleWorktrees>(
    ({ project, idle }) => [
      'worktrees',
      'stale',
      ...(idle === undefined ? [] : [`--idle=${idle}`]),
      '--',
      project,
    ],
  ),
  /** One token for the finished worktrees among `paths`. */
  'worktrees.previewStale': commandWith<{ project: string; paths: string[] }, StalePreview>(
    ({ project, paths }) => [
      'worktrees',
      'preview',
      '--action=remove',
      '--stale',
      ...paths.map((path) => `--only=${path}`),
      '--',
      project,
    ],
  ),
  'worktrees.applyStale': commandWith<{ project: string; token: string }, Recorded<StaleRemoved>>(
    ({ project, token }) => [
      'worktrees',
      'apply',
      '--action=remove',
      '--stale',
      `--token=${token}`,
      '--',
      project,
    ],
  ),
  'worktrees.progress': commandWith<{ project: string }, WorktreeProgress>(({ project }) => [
    'worktrees',
    'progress',
    '--',
    project,
  ]),
  /** Keeps a worktree out of every cleanup, or lets one list it again. */
  'worktrees.pin': commandWith<
    { project: string; path: string; pinned: boolean },
    { path: string; pinned: boolean }
  >(({ project, path, pinned }) => ['worktrees', pinned ? 'pin' : 'unpin', '--', project, path]),
  /** A worktree was opened, which keeps the sweep from it for a day. */
  'worktrees.visit': commandWith<{ project: string; path: string }, { openedAt: string }>(
    ({ project, path }) => ['worktrees', 'visit', '--', project, path],
  ),
  /** Removes what cleanupAfterDays says, at most once an hour. */
  'worktrees.sweep': command<Sweep>('worktrees', 'sweep'),
  /** What it would remove now were the profile's cleanupAfterDays `after`. */
  'worktrees.previewSweep': commandWith<{ after: number }, SweepPreview>(({ after }) => [
    'worktrees',
    'sweep',
    '--preview',
    `--after=${after}`,
  ]),
};

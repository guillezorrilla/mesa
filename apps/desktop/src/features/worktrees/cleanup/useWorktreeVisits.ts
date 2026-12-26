import type { TreeRow } from '@mesa/core';
import { useEffect } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { WorkspaceView } from '@/lib/window/workspaceView';

/** Opened again this often while it stays on screen. */
const AGAIN_MS = 3_600_000;

/**
 * Records that these worktrees are open in the app (mesa worktrees visit), now and each hour they
 * stay so: the cleanup sweep leaves one alone for a day after. One that is gone is no error.
 */
export function useWorktreeVisits(open: readonly { project: string; path: string }[]) {
  const call = useCall();
  // By value: the board's rows are new objects on every read.
  const key = JSON.stringify(open.map(({ project, path }) => ({ project, path })));
  useEffect(() => {
    const trees: { project: string; path: string }[] = JSON.parse(key);
    if (trees.length === 0) return;
    const visit = () => {
      for (const tree of trees) void call('worktrees.visit', tree);
    };
    visit();
    const timer = window.setInterval(visit, AGAIN_MS);
    return () => window.clearInterval(timer);
  }, [key, call]);
}

/** The worktrees of the session in view, its own and each additional project's. */
export function openWorktrees(view: WorkspaceView, sessions: readonly TreeRow[]) {
  const shown = view.kind === 'session' ? sessions.find((s) => s.id === view.id) : undefined;
  if (!shown?.managed) return [];
  const { project, worktree, additional = [] } = shown;
  return [...(worktree ? [{ project, worktree }] : []), ...additional].map((each) => ({
    project: each.project,
    path: each.worktree.path,
  }));
}

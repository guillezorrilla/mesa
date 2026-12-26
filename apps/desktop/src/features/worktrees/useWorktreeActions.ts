import type { WorktreeAction, WorktreePreview, WorktreeRow } from '@mesa/core';
import { worktreeName } from '@mesa/core/browser';
import { useState } from 'react';
import { said } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

/**
 * What a worktree's row does: recycle and remove, each after the guarded preview it asks about,
 * and unpin. `refresh` reads the rows again, and `reload` the rows and their sizes.
 */
export function useWorktreeActions(
  project: string,
  { refresh, reload }: { refresh: () => Promise<unknown>; reload: () => Promise<unknown> },
) {
  const run = useRun();
  const { acting, act } = useAct();
  const [asked, setAsked] = useState<{ tree: WorktreeRow; preview: WorktreePreview }>();
  const [deleteBranch, setDeleteBranch] = useState(false);
  // The row an apply is changing, which says so until the list reloads.
  const [applying, setApplying] = useState<{ path: string; action: WorktreeAction }>();
  const ask = (action: WorktreeAction, tree: WorktreeRow) =>
    act(async () => {
      const preview = await run('worktrees.preview', {
        project,
        action,
        path: tree.path,
      });
      if (preview) {
        setDeleteBranch(false);
        setAsked({ tree, preview });
      }
      return undefined;
    });
  const apply = (force: boolean) =>
    act(async () => {
      if (!asked) return undefined;
      const { preview, tree } = asked;
      setAsked(undefined);
      setApplying({ path: tree.path, action: preview.action });
      const done = await run('worktrees.apply', {
        project,
        action: preview.action,
        token: preview.token,
        path: tree.path,
        force,
        deleteBranch: preview.action === 'recycle' && deleteBranch,
      });
      await reload();
      setApplying(undefined);
      if (!done) return undefined;
      const what =
        preview.action === 'recycle'
          ? `Recycled ${worktreeName(tree)} to ${done.base}${done.fetchFailed ? ' (could not fetch origin first; it may be behind)' : ''}${done.branchKept ? `; kept branch ${done.branch}: ${done.branchKept}` : ''}`
          : `Removed worktree ${worktreeName(tree)}`;
      return said(what, done);
    });
  const unpin = (tree: WorktreeRow) =>
    act(async () => {
      const done = await run('worktrees.pin', {
        project,
        path: tree.path,
        pinned: false,
      });
      await refresh();
      return done && said(`Unpinned ${worktreeName(tree)}`);
    });
  return {
    acting,
    /** The worktree asked about, with what the action would do to it. */
    asked,
    cancel: () => setAsked(undefined),
    deleteBranch,
    setDeleteBranch,
    applying,
    ask,
    apply,
    unpin,
  };
}

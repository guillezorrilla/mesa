import type { Config, ProjectRow } from '@mesa/core';
import { useEffect } from 'react';
import { useClient } from '@/lib/bridge/MesaRoot';
import { useCall } from '@/lib/calls/useCommand';
import { dropSwept } from '../review/reviewStore';

/** How often the app asks for a sweep, which core runs at most once an hour. */
export const CLEANUP_PASS_MS = 10 * 60_000;

/** Whether any worktree may go by itself: the profile or a project of it has a number of days. */
export const cleanupIsOn = (config?: Config, projects: readonly ProjectRow[] = []) =>
  [config, ...projects.map((project) => project.overrides)].some(
    (settings) => settings?.worktrees?.cleanupAfterDays,
  );

/**
 * While `worktrees.cleanupAfterDays` is `on`, the profile's or a project's, asks for the cleanup
 * sweep (mesa worktrees sweep) now and every ten minutes. What it removed shows in the Inbox and
 * leaves the project's cards and review; a failed pass is quiet, and the next one tries again.
 */
export function useCleanupPass(on: boolean) {
  const call = useCall();
  const client = useClient();
  useEffect(() => {
    if (!on) return;
    const pass = async () => {
      const done = await call('worktrees.sweep');
      if (!done.ok) return;
      for (const { project, rows } of done.data.projects) {
        if (rows.length > 0) dropSwept(client, project, rows);
      }
    };
    void pass();
    const timer = window.setInterval(() => void pass(), CLEANUP_PASS_MS);
    return () => window.clearInterval(timer);
  }, [on, call, client]);
}

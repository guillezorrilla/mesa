import { useEffect } from 'react';
import { useClient } from '@/lib/MesaRoot';
import { useCall } from '@/lib/useCommand';
import { reviewOf, without } from '../review/reviewStore';

/** How often the app asks for a sweep, which core runs at most once an hour. */
export const CLEANUP_PASS_MS = 10 * 60_000;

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
        if (rows.length === 0) continue;
        const review = reviewOf(client, project);
        const { scan, swept } = review.get();
        review.set({
          scan: without(scan, new Set(rows.map((row) => row.path))),
          swept: swept + 1,
        });
      }
    };
    void pass();
    const timer = window.setInterval(() => void pass(), CLEANUP_PASS_MS);
    return () => window.clearInterval(timer);
  }, [on, call, client]);
}

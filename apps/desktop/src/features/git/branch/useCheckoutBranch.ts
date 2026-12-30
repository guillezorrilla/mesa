import type { GitChange } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useLook } from '@/lib/calls/useCommand';

const EVERY_MS = 10_000;

/** A checkout's work not in its base yet: files not committed, and with none, its commits ahead. */
export type CheckoutWork = { changed: number; ahead: number };

/**
 * The branch a checkout is on now and the work in it, looked at again now and then and as `open`,
 * the panel beside it, changes; undefined until it is known. An agent switches it without telling
 * Mesa. With no panel open nobody sees the commits ahead, so they are not read.
 */
export function useCheckoutBranch(project?: string, checkout?: string, open?: string) {
  const look = useLook();
  const [found, setFound] = useState<{
    key: string;
    branch?: string;
    changes: GitChange[];
    work: CheckoutWork;
  }>();
  const key = `${project} ${checkout}`;
  useEffect(() => {
    if (!project) return;
    const key = `${project} ${checkout}`;
    let over = false;
    let asked = 0;
    let shown = 0;
    const read = async () => {
      const turn = ++asked;
      // A slow look never replaces what a later one found.
      const late = () => over || turn < shown;
      const status = await look('git.status', { project, checkout });
      if (late() || !status.ok) return;
      shown = turn;
      const branch = status.data.branch ?? undefined;
      const { changes } = status.data;
      const changed = changes.length;
      setFound((was) => ({
        key,
        branch,
        changes,
        work: {
          changed,
          ahead: was?.key === key && was.branch === branch ? was.work.ahead : 0,
        },
      }));
      if (changed || !open) return;
      const branches = await look('git.branches', { project, checkout });
      if (late() || !branches.ok) return;
      setFound({ key, branch, changes, work: { changed, ahead: branches.data.ahead ?? 0 } });
    };
    const timer = window.setInterval(() => void read(), EVERY_MS);
    void read();
    return () => {
      over = true;
      window.clearInterval(timer);
    };
  }, [look, project, checkout, open]);
  return found?.key === key ? found : undefined;
}

import type { SweepPreview } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';

/**
 * What a sweep would remove now were cleanup on after `days` (mesa worktrees sweep --preview), or
 * why that could not be read, and which of it has been pinned since. `toggle` pins or unpins one.
 * For one `project` it reads that project's finished worktrees (mesa worktrees stale --idle): the
 * sweep's preview keeps to the days a project already set for itself.
 */
export function useSweepPreview(days: number, project?: string) {
  const call = useCall();
  const toast = useToast();
  const [found, setFound] = useState<SweepPreview>();
  const [error, setError] = useState<string>();
  const [pinned, setPinned] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    let shown = true;
    const read = async () => {
      if (!project) return call('worktrees.previewSweep', { after: days });
      const reply = await call('worktrees.stale', { project, idle: days });
      if (!reply.ok) return reply;
      const { rows, totalBytes, unknown } = reply.data;
      const one = { project, afterDays: days, rows, totalBytes, unknown };
      return { ...reply, data: { projects: [one], errors: [] } };
    };
    void read().then((reply) => {
      if (!shown) return;
      if (reply.ok) setFound(reply.data);
      else setError(reply.error.message);
    });
    return () => {
      shown = false;
    };
  }, [call, days, project]);
  const toggle = async (project: string, path: string) => {
    const pin = !pinned.has(path);
    const done = await call('worktrees.pin', { project, path, pinned: pin });
    if (!done.ok) return toast(done.error.message);
    setPinned((last) => {
      const next = new Set(last);
      if (pin) next.add(path);
      else next.delete(path);
      return next;
    });
  };
  return { found, error, pinned, toggle };
}

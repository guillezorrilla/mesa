import type { SweepPreview } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';

/**
 * What a sweep would remove now were cleanup on after `days` (mesa worktrees sweep --preview), or
 * why that could not be read, and which of it has been pinned since. `toggle` pins or unpins one.
 */
export function useSweepPreview(days: number) {
  const call = useCall();
  const toast = useToast();
  const [found, setFound] = useState<SweepPreview>();
  const [error, setError] = useState<string>();
  const [pinned, setPinned] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    let shown = true;
    void call('worktrees.previewSweep', { after: days }).then((reply) => {
      if (!shown) return;
      if (reply.ok) setFound(reply.data);
      else setError(reply.error.message);
    });
    return () => {
      shown = false;
    };
  }, [call, days]);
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

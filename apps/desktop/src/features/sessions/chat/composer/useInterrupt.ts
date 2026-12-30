import type { TreeRow } from '@mesa/core';
import { liveAgent } from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';

/** How long Stopping holds before Stop can be pressed again, for a turn that does not end. */
const STOP_HOLD_MS = 10_000;

/**
 * Stop for a session's chat (#1222): `working` while its agent is mid-turn, `stop` interrupts it
 * through its host or, in its terminal, with Esc, and `stopping` holds from the press until the turn ends or the
 * stop is refused (toasted, and `stop` answers false), so a second press cannot cut the next turn.
 */
export function useInterrupt(row?: TreeRow) {
  const call = useCall();
  const toast = useToast();
  const working = Boolean(
    row && liveAgent(row) && !row.background && row.lastState.state === 'working',
  );
  const [stopping, setStopping] = useState(false);
  if (stopping && !working) setStopping(false);
  // A stop the host took whose turn has not ended yet: Stop again after a while.
  useEffect(() => {
    if (!stopping) return;
    const timer = window.setTimeout(() => setStopping(false), STOP_HOLD_MS);
    return () => window.clearTimeout(timer);
  }, [stopping]);
  const stop = async () => {
    if (!row || stopping) return false;
    setStopping(true);
    const done = await call('sessions.interrupt', { id: row.id });
    if (!done.ok) {
      setStopping(false);
      toast(done.error.message, 'alert');
    }
    return done.ok;
  };
  return { working, stopping, stop };
}

import { useEffect } from 'react';
import { useScheduler } from '../scheduler/useScheduler';

const PENDING_INTERVAL_MS = 60_000;

/**
 * How many automation runs wait for approval, read again every minute; a scheduler removed
 * meanwhile shows everywhere with it.
 */
export function usePendingRuns() {
  const { data, refresh } = useScheduler();
  useEffect(() => {
    const timer = window.setInterval(() => void refresh(), PENDING_INTERVAL_MS);
    return () => window.clearInterval(timer);
  }, [refresh]);
  return data?.runs.filter((run) => run.status === 'pending').length ?? 0;
}

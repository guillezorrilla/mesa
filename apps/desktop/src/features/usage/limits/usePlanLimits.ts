import { useCallback, useState } from 'react';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';

/**
 * `mesa usage limits` (#1314): read when mounted, and every `everyMs` when given; `refreshAll`
 * asks every agent's provider again first (`--refresh`) and shows it in every reader. Each read
 * also raises core's Inbox notice for a limit at `usage.limitWarnAt`.
 */
export function usePlanLimits(everyMs?: number) {
  const limits = useCommand('usage.limits');
  const run = useRun();
  const [refreshing, setRefreshing] = useState(false);
  const { refresh, refreshEverywhere } = limits;
  useEvery(refresh, everyMs);
  const refreshAll = useCallback(async () => {
    setRefreshing(true);
    try {
      await run('usage.limitsRefresh');
      await refreshEverywhere();
    } finally {
      setRefreshing(false);
    }
  }, [run, refreshEverywhere]);
  return {
    agents: limits.data?.agents,
    loading: !limits.data && limits.busy,
    /** Why there are none to show. */
    failed: limits.data ? undefined : limits.error?.message,
    refreshing,
    refreshAll,
    /** Reads the limits again in every reader, asking no provider. */
    reload: refreshEverywhere,
  };
}

/** What usePlanLimits gives its readers. */
export type PlanLimits = ReturnType<typeof usePlanLimits>;

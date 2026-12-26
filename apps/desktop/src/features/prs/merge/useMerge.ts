import type { PrMergeMethod } from '@mesa/core';
import { useRun } from '@/lib/calls/useCommand';
import type { PrRef } from '@/lib/client/projects/prs';
import type { Confirmed } from './MergeDialog';

/** How the person merges it: the way, unless the default is left to core, and now or once it is ready. */
export type Merging = Confirmed & { method?: PrMergeMethod; auto?: boolean };

/** Merges the pull request as it was confirmed, then reads it again: one refused may have moved. */
export function useMerge({ project, number }: PrRef, changed: () => Promise<void>) {
  const run = useRun();
  return async ({ method, yes, head, auto }: Merging) => {
    const ref = { project, number, method, head, ...(auto ? { auto: 'on' as const } : {}) };
    await run('prs.merge', yes ? { ...ref, yes } : ref);
    await changed();
  };
}

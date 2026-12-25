import type { MergeMethod } from '@mesa/core';
import { useRun } from '@/lib/calls/useCommand';
import type { PrRef } from '@/lib/client/projects/prs';
import { useSharedPrs } from '../usePrs';

/** What is done to the pull request from its screen; `read` reads it again after each. */
export function usePrActs({ project, number }: PrRef, read: () => Promise<void>) {
  const run = useRun();
  const listed = useSharedPrs();
  // My drafts and a merge change whose turn it is, so the Reviews list is read again too.
  const changed = async () => {
    void listed?.list.refresh();
    await read();
  };
  return {
    discard: async (id: string) => {
      if (await run('prs.discard', { project, number, id })) await changed();
    },
    /** Whether it was. */
    resolve: async (thread: string, resolved: boolean) => {
      const ref = { project, number, thread };
      const done = await run('prs.resolve', resolved ? ref : { ...ref, reopen: true });
      if (done) await read();
      return Boolean(done);
    },
    /** Merges now, or with `auto` once GitHub finds it ready. */
    merge: async (method: MergeMethod, yes: boolean, auto: boolean) => {
      const ref = { project, number, method, ...(auto ? { auto: 'on' as const } : {}) };
      if (await run('prs.merge', yes ? { ...ref, yes } : ref)) await changed();
    },
    cancelAutoMerge: async () => {
      if (await run('prs.merge', { project, number, auto: 'off' })) await read();
    },
  };
}

export type PrActs = ReturnType<typeof usePrActs>;

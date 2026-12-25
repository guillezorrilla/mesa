import type { Result } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { useTransition } from 'react';
import { said, useToast, warningOf } from '@/components/status/Toast';
import { useCall, useRun } from '@/lib/calls/useCommand';
import type { DraftPlace, FinishAs, PrRef } from '@/lib/client/projects/prs';
import type { Merging } from '../merge/MergeButton';
import { useSharedPrs } from '../usePrs';
import { type Finding, keepingOrder } from './drafts';

const FINISHED: Record<FinishAs, string> = {
  comment: 'Commented on',
  approve: 'Approved',
  changes: 'Requested changes on',
};

/** What is done to the pull request from its screen; `read` reads it again after each. */
export function usePrActs({ project, number }: PrRef, read: () => Promise<void>) {
  const run = useRun();
  const call = useCall();
  const toast = useToast();
  const listed = useSharedPrs();
  const [keeping, startKeeping] = useTransition();
  // My drafts and a merge change whose turn it is, so the Reviews list is read again too.
  const changed = async () => {
    void listed?.list.refresh();
    await read();
  };
  /**
   * A write that a field waits on: why it failed, for the field to say, or nothing. The pull
   * request is read again either way, as one whose answer was lost may have gone through.
   */
  const written = async (result: Result<{ warning?: string }>) => {
    await changed();
    if (!result.ok) return result.error.message;
    const warning = warningOf(result.data);
    if (warning) toast(warning.text, warning.tone);
    return undefined;
  };
  return {
    read,
    /** Leaves a draft on lines or in a thread. */
    draft: async (place: DraftPlace, text: string) =>
      written(await call('prs.draft', { project, number, place, text })),
    editDraft: async (id: string, text: string) =>
      written(await call('prs.editDraft', { project, number, id, text })),
    /** Findings are being made mine. */
    keeping,
    /** Makes `findings` my own drafts, one after the other, and says which ones did not become so. */
    keep: (findings: readonly Finding[]) =>
      startKeeping(async () => {
        const failed: string[] = [];
        for (const { id } of keepingOrder(findings)) {
          const result = await call('prs.keep', { project, number, id });
          if (!result.ok) failed.push(result.error.message);
        }
        await changed();
        const [why] = failed;
        if (!why) return;
        const some = `${failed.length} of ${findings.length} findings were not kept: ${why}`;
        toast(findings.length > 1 ? some : why);
      }),
    /** Sends my review of `head`, and says so; resolves to why not when it did not go. */
    finish: async (as: FinishAs, text: string, head?: string) => {
      const result = await call('prs.finish', { project, number, as, text, head });
      await changed();
      if (!result.ok) return result.error.message;
      const { comments, heldBack } = result.data;
      const held = heldBack ? `; ${counted(heldBack, 'finding')} not sent` : '';
      const done = `${FINISHED[as]} #${number}, with ${counted(comments, 'comment')}${held}`;
      const { text: words, tone } = said(done, result.data);
      toast(words, tone);
      return undefined;
    },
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
    merge: async ({ method, yes, head, auto }: Merging) => {
      const ref = { project, number, method, head, ...(auto ? { auto: 'on' as const } : {}) };
      await run('prs.merge', yes ? { ...ref, yes } : ref);
      // One refused may have moved, or stand otherwise than it showed.
      await changed();
    },
    cancelAutoMerge: async () => {
      if (await run('prs.merge', { project, number, auto: 'off' })) await read();
    },
  };
}

export type PrActs = ReturnType<typeof usePrActs>;

import type { StaleRemoved, StaleWorktree, WorktreeProgress } from '@mesa/core';
import { counted, formatBytes } from '@mesa/core/browser';
import { useEffect, useMemo, useRef, useSyncExternalStore } from 'react';
import { said, useToast } from '@/components/Toast';
import { useClient } from '@/lib/MesaRoot';
import { useCall } from '@/lib/useCommand';
import { reviewOf, without } from './reviewStore';

/** How often a running scan's or removal's progress is read. */
const LOOK_MS = 1_000;

export const bytesOf = (rows: readonly { sizeBytes: number | null }[]) =>
  rows.reduce((sum, row) => sum + (row.sizeBytes ?? 0), 0);

/**
 * A project's Review worktrees (reviewStore.ts) and what it does: scan, pin, and remove what is
 * checked. A scan or a removal goes on when the dialog or the screen closes, and ends in a toast.
 * `onChanged` hears that the project's worktrees changed.
 */
export function useReview(project: string, onChanged: () => Promise<unknown>) {
  const client = useClient();
  const call = useCall();
  const toast = useToast();
  const store = reviewOf(client, project);
  const review = useSyncExternalStore(store.subscribe, store.get);
  const changed = useRef(onChanged);
  changed.current = onChanged;
  const swept = useRef(review.swept);
  useEffect(() => {
    if (swept.current === review.swept) return;
    swept.current = review.swept;
    void changed.current();
  }, [review.swept]);

  const actions = useMemo(() => {
    /** `work`, with the project's progress read while it runs. */
    const watched = async <T>(work: Promise<T>, look: (at: WorktreeProgress) => void) => {
      let running = true;
      const timer = window.setInterval(async () => {
        const at = await call('worktrees.progress', { project });
        if (running && at.ok) look(at.data);
      }, LOOK_MS);
      try {
        return await work;
      } finally {
        running = false;
        window.clearInterval(timer);
      }
    };

    const scan = async () => {
      const { scanning, removing } = store.get();
      if (scanning || removing) return;
      store.set({
        scanning: { done: 0, total: 0, rows: [] },
        failed: {},
        stopped: undefined,
      });
      const found = await watched(call('worktrees.stale', { project }), (at) => {
        if (at.scan) store.set({ scanning: at.scan });
      });
      store.set({ scanning: undefined });
      if (!found.ok) return toast(found.error.message);
      store.set({ scan: found.data, scannedAt: new Date().toISOString() });
    };

    const pin = async (row: StaleWorktree) => {
      const kept = await call('worktrees.pin', { project, path: row.path, pinned: true });
      if (!kept.ok) return toast(kept.error.message);
      store.set({ scan: without(store.get().scan, new Set([row.path])) });
      void changed.current();
      toast(`Pinned ${row.branch}: Cleanup leaves it out until you unpin its card`, 'confirmation');
    };

    /** Forgets the registrations whose folder is gone; why not, when it is refused. */
    const forgetLost = async () => {
      const preview = await call('worktrees.preview', { project, action: 'cleanup' });
      if (!preview.ok) return preview.error.message;
      if (!preview.data.allowed) return preview.data.reasons.join('; ');
      const { token } = preview.data;
      const done = await call('worktrees.apply', { project, action: 'cleanup', token });
      return done.ok ? done.data.warning : done.error.message;
    };

    /** The batch under one token: what it removed and where it stopped, or why it did not start. */
    const removeBatch = async (
      paths: string[],
    ): Promise<{ removed?: StaleRemoved; failed: Record<string, string>; error?: string }> => {
      const preview = await call('worktrees.previewStale', { project, paths });
      if (!preview.ok) return { failed: {}, error: preview.error.message };
      // One that is no longer finished stops it here, before anything is removed.
      const failed = Object.fromEntries(
        preview.data.leftOut.map(({ path, reason }) => [path, reason]),
      );
      for (const path of paths) {
        if (!failed[path] && !preview.data.rows.some((row) => row.path === path)) {
          failed[path] = 'it is no longer a worktree of this project';
        }
      }
      if (Object.keys(failed).length > 0) return { failed };
      const { token } = preview.data;
      const applied = await watched(call('worktrees.applyStale', { project, token }), (at) => {
        if (at.remove) store.set({ removing: at.remove });
      });
      if (!applied.ok) return { failed: {}, error: applied.error.message };
      const stop = applied.data.failed;
      return { removed: applied.data, failed: stop ? { [stop.path]: stop.message } : {} };
    };

    const remove = async (rows: readonly StaleWorktree[], lost: number) => {
      if (store.get().removing) return;
      // One that stopped an earlier run, and is not in this one, keeps saying why.
      const before = store.get().failed;
      store.set({
        removing: { total: rows.length, rows: [], current: rows[0]?.path },
        stopped: undefined,
      });
      const notForgotten = lost > 0 ? await forgetLost() : undefined;
      const { removed, failed, error } =
        rows.length > 0
          ? await removeBatch(rows.map((row) => row.path))
          : { removed: undefined, failed: {}, error: undefined };
      const gone = removed?.rows ?? [];
      const freedBytes = removed?.freedBytes ?? 0;
      const stuck = Object.keys(failed);
      const wasOpen = store.get().open;
      const stays = stuck.length > 0 || error !== undefined || notForgotten !== undefined;
      store.set({
        removing: undefined,
        scan: without(store.get().scan, new Set(gone.map((row) => row.path))),
        failed: { ...before, ...failed },
        stopped: stuck.length > 0 ? { count: gone.length, freedBytes } : undefined,
        open: wasOpen && stays,
      });
      await changed.current();
      const done = [
        ...(gone.length > 0
          ? [`Removed ${counted(gone.length, 'worktree')}, freed ${formatBytes(freedBytes)}`]
          : []),
        ...(lost > 0 && notForgotten === undefined
          ? [`${gone.length > 0 ? 'forgot' : 'Forgot'} ${counted(lost, 'lost registration')}`]
          : []),
      ].join('; ');
      const branchOf = (path: string) => rows.find((row) => row.path === path)?.branch ?? path;
      const warning = [
        ...(error ? [error] : []),
        ...(notForgotten ? [notForgotten] : []),
        ...gone.flatMap((row) =>
          row.branchKept ? [`kept branch ${row.branch}: ${row.branchKept}`] : [],
        ),
        // The open dialog says it in its row.
        ...(wasOpen ? [] : stuck.map((path) => `${branchOf(path)} stays: ${failed[path]}`)),
      ].join('; ');
      if (done) {
        const message = said(done, warning ? { warning } : undefined);
        toast(message.text, message.tone);
      } else if (warning) toast(warning);
    };

    return {
      scan,
      pin,
      remove,
      open: () => {
        store.set({ open: true });
        const { scan: kept } = store.get();
        if (!kept) void scan();
      },
      close: () => store.set({ open: false }),
      check: (paths: readonly string[], on: boolean) => {
        const unchecked = new Set(store.get().unchecked);
        for (const path of paths) {
          if (on) unchecked.delete(path);
          else unchecked.add(path);
        }
        store.set({ unchecked });
      },
      setForget: (forget: boolean) => store.set({ forget }),
    };
  }, [store, call, toast, project]);
  return { review, ...actions };
}

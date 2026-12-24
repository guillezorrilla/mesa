import type { StaleWorktree } from '@mesa/core';
import { useEffect, useEffectEvent, useMemo, useRef, useSyncExternalStore } from 'react';
import { useToast } from '@/components/status/Toast';
import { useClient } from '@/lib/bridge/MesaRoot';
import { useCall } from '@/lib/calls/useCommand';
import { useLatest } from '@/lib/useLatest';
import { forgetLost } from './forgetLost';
import { removalMessage } from './removalMessage';
import { removeFinished } from './removeFinished';
import { reviewOf, without } from './reviewStore';
import { watchProgress } from './watchProgress';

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
  const changed = useLatest(onChanged);
  const sweptAway = useEffectEvent(onChanged);
  const swept = useRef(review.swept);
  useEffect(() => {
    if (swept.current === review.swept) return;
    swept.current = review.swept;
    void sweptAway();
  }, [review.swept]);

  const actions = useMemo(() => {
    const scan = async () => {
      const { scanning, removing } = store.get();
      if (scanning || removing) return;
      store.set({
        scanning: { done: 0, total: 0, rows: [] },
        failed: {},
        stopped: undefined,
      });
      const found = await watchProgress(
        call,
        project,
        call('worktrees.stale', { project }),
        (at) => {
          if (at.scan) store.set({ scanning: at.scan });
        },
      );
      store.set({ scanning: undefined });
      if (!found.ok) return toast(found.error.message);
      store.set({ scan: found.data, scannedAt: new Date().toISOString() });
    };

    const pin = async (row: StaleWorktree) => {
      const kept = await call('worktrees.pin', { project, path: row.path, pinned: true });
      if (!kept.ok) return toast(kept.error.message);
      store.set({ scan: without(store.get().scan, [row]) });
      void changed.current();
      toast(`Pinned ${row.branch}: Cleanup leaves it out until you unpin it`, 'confirmation');
    };

    const remove = async (rows: readonly StaleWorktree[], lost: number) => {
      if (store.get().removing) return;
      // One that stopped an earlier run, and is not in this one, keeps saying why.
      const before = store.get().failed;
      store.set({
        removing: { total: rows.length, rows: [], current: rows[0]?.path },
        stopped: undefined,
      });
      const notForgotten = lost > 0 ? await forgetLost(call, project) : undefined;
      const paths = rows.map((row) => row.path);
      const removal = await removeFinished(call, project, paths, (at) =>
        store.set({ removing: at }),
      );
      const { removed, failed, error } = removal;
      const gone = removed?.rows ?? [];
      const isStuck = Object.keys(failed).length > 0;
      const wasOpen = store.get().open;
      const stays = isStuck || error !== undefined || notForgotten !== undefined;
      store.set({
        removing: undefined,
        scan: without(store.get().scan, gone),
        failed: { ...before, ...failed },
        stopped: isStuck ? { count: gone.length, freedBytes: removed?.freedBytes ?? 0 } : undefined,
        open: wasOpen && stays,
      });
      await changed.current();
      const message = removalMessage({ rows, lost, removal, notForgotten, open: wasOpen });
      if (message) toast(message.text, message.tone);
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
  }, [store, call, toast, project, changed]);
  return { review, ...actions };
}

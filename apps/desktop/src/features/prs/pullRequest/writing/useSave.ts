import { useSyncExternalStore } from 'react';
import { useClient } from '@/lib/bridge/MesaRoot';
import type { Client } from '@/lib/client';
import type { PrRef } from '@/lib/client/projects/prs';
import { prKey } from '../../prKey';

/** A save under way, or why the last one did not go through. */
type Save = { busy: boolean; failed?: string };

const IDLE: Save = { busy: false };
const saves = new WeakMap<Client, Map<string, Save>>();
const followers = new Set<() => void>();
const follow = (told: () => void) => {
  followers.add(told);
  return () => void followers.delete(told);
};

/**
 * The save of what field `id` of the pull request has. It is the field's, not its component's: one
 * drawn elsewhere, or on a screen opened again, still knows of it, so nothing is sent twice.
 */
export function useSave(pr: PrRef, id: string) {
  const client = useClient();
  const all = saves.get(client) ?? new Map<string, Save>();
  saves.set(client, all);
  const key = `${prKey(pr)}.${id}`;
  const { busy, failed } = useSyncExternalStore(follow, () => all.get(key) ?? IDLE);
  const set = (save: Save | undefined) => {
    if (save) all.set(key, save);
    else all.delete(key);
    for (const told of followers) told();
  };
  return {
    busy,
    failed,
    /** Forgets why it failed. */
    clear: () => set(undefined),
    /** Runs `send`, which resolves to why it did not go; then `done` when it did. */
    run: async (send: () => Promise<string | undefined>, done: () => void) => {
      if (all.get(key)?.busy) return;
      set({ busy: true });
      const why = await send();
      set(why === undefined ? undefined : { busy: false, failed: why });
      if (why === undefined) done();
    },
  };
}

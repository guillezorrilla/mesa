import type { MachineRemoved, MachineTest } from '@mesa/core';
import { useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import type { Place } from '@/lib/place/usePlace';
import { askMac } from './askMac';

/** What the list does with a machine in place, one at a time: tests it, copies its notes, removes it. */
export function useMachineActs(
  name: string,
  place: Place,
  onRemoved: (gone: MachineRemoved) => void,
) {
  const { mac } = place;
  const { acting, act } = useAct();
  const [doing, setDoing] = useState<'test' | 'copy' | 'remove' | 'sign-in'>();
  const [tried, setTried] = useState<{ test?: MachineTest; error?: string }>();
  const does = (what: NonNullable<typeof doing>, run: () => Promise<void>) =>
    void act(async () => {
      setTried(undefined);
      setDoing(what);
      await run();
      setDoing(undefined);
      return undefined;
    });
  const test = () =>
    does('test', async () => {
      const answer = await askMac(mac, 'machines.test', { name });
      setTried(answer.ok ? { test: answer.data } : { error: answer.error.message });
    });
  const keepNotes = () =>
    does('copy', async () => {
      const synced = await askMac(mac, 'machines.vault.sync', { name });
      if (!synced.ok) setTried({ error: synced.error.message });
      await place.refreshKnown();
    });
  /** For a machine at Google: the sign-in is what opens its gateway. */
  const signIn = () =>
    does('sign-in', async () => {
      const answer = await askMac(mac, 'machines.create', { signIn: true });
      if (!answer.ok) setTried({ error: answer.error.message });
      else if (answer.data.at === 'sign-in') setTried({ error: answer.data.message });
    });
  const remove = () =>
    does('remove', async () => {
      const gone = await askMac(mac, 'machines.remove', { name });
      if (!gone.ok) return setTried({ error: gone.error.message });
      if (place.machine === name) place.show();
      onRemoved(gone.data);
      await place.refreshKnown();
    });
  return { acting, doing, tried, test, keepNotes, signIn, remove };
}

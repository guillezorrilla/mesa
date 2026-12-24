import { useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';

/** Adds a machine by its name in the SSH config, then runs `onAdded` with its name. */
export function useAddMachine(onAdded: (name: string) => void) {
  const { mac, refreshKnown } = usePlace();
  const { acting, act } = useAct();
  const [error, setError] = useState<string>();
  const add = (alias: string, profile: string) =>
    act(async () => {
      setError(undefined);
      const made = await askMac(mac, 'machines.add', { alias, profile });
      if (!made.ok) {
        setError(made.error.message);
        return undefined;
      }
      await refreshKnown();
      onAdded(made.data.name);
      return undefined;
    });
  return { adding: acting, error, add };
}

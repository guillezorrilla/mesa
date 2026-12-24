import type { MachineConnect } from '@mesa/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';

/**
 * Connects `to` as far as it goes alone, now and on each `go` with what the person gave. A password is
 * passed on and kept nowhere.
 */
export function useConnect(to: string, onDone: (name: string) => void) {
  const { mac, refreshKnown } = usePlace();
  const { acting, act } = useAct();
  const [stand, setStand] = useState<MachineConnect>();
  /** What Mesa could not even start on, such as an address that is none. */
  const [error, setError] = useState<string>();
  /** The fingerprint the person said yes to. */
  const [trusted, setTrusted] = useState<string>();
  const left = useRef(false);
  const go = (given: { trust?: string; password?: string } = {}) =>
    void act(async () => {
      const trust = given.trust ?? trusted;
      setTrusted(trust);
      setError(undefined);
      const answer = await askMac(mac, 'machines.connect', {
        to,
        trust,
        password: given.password,
      });
      await refreshKnown();
      // The window was closed meanwhile: it does not come back by itself.
      if (left.current) return undefined;
      if (!answer.ok) setError(answer.error.message);
      else {
        setStand(answer.data);
        // The next yes is to the key it has then.
        if (answer.data.at === 'trust') setTrusted(undefined);
        if (answer.data.at === 'done') onDone(answer.data.name);
      }
      return undefined;
    });
  const first = useEffectEvent(() => go());
  useEffect(() => {
    left.current = false;
    first();
    return () => {
      left.current = true;
    };
  }, []);
  return { stand, error, busy: acting, go };
}

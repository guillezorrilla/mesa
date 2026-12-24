import type { Result } from '@mesa/core';
import { useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import type { Client } from '@/lib/client';
import { usePlace } from '@/lib/place/usePlace';
import { answered } from '../askMac';

/** Runs what does a step, on this Mac's Mesa; then `onDone`, or what went wrong. */
export function useStep(onDone: () => Promise<unknown>) {
  const { mac } = usePlace();
  const { acting, act } = useAct();
  const [error, setError] = useState<string>();
  const run = (step: (mac: Client) => Promise<Result<unknown>>) =>
    void act(async () => {
      if (!mac) return undefined;
      setError(undefined);
      const answer = await answered(step(mac));
      if (answer.ok) void onDone();
      else setError(answer.error.message);
      return undefined;
    });
  return { acting, error, run };
}

import type { MachineSetup, SetupStepId } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import { usePlace } from '@/lib/place/usePlace';
import { NO_ANSWER } from '../machineWords';

export type Look = (change?: {
  skip?: SetupStepId;
  unskip?: SetupStepId;
}) => Promise<MachineSetup | undefined>;

/** A machine's steps, read off it now and on each `look`; what was read stays while it is read again. */
export function useSetup(name: string) {
  const { mac, refreshKnown } = usePlace();
  const [setup, setSetup] = useState<MachineSetup>();
  const [error, setError] = useState<string>();
  const [looking, setLooking] = useState(true);
  const look = useCallback<Look>(
    async (change = {}) => {
      setLooking(true);
      setError(undefined);
      const read = await mac?.call('machines.setup', { name, ...change }).catch(() => undefined);
      if (read?.ok) setSetup(read.data);
      else setError(read?.error.message ?? NO_ANSWER);
      setLooking(false);
      await refreshKnown();
      return read?.ok ? read.data : undefined;
    },
    [mac, name, refreshKnown],
  );
  useEffect(() => void look(), [look]);
  return { setup, error, looking, look };
}

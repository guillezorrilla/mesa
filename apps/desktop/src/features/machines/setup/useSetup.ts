import type { MachineSetup } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';

/** What a machine has, read off it now and on each `look`; what was read stays while it is read again. */
export function useSetup(name: string) {
  const { mac, refreshKnown } = usePlace();
  const [setup, setSetup] = useState<MachineSetup>();
  const [error, setError] = useState<string>();
  const [looking, setLooking] = useState(true);
  const look = useCallback(async () => {
    setLooking(true);
    setError(undefined);
    const read = await askMac(mac, 'machines.setup', { name });
    if (read.ok) setSetup(read.data);
    else setError(read.error.message);
    setLooking(false);
    await refreshKnown();
    return read.ok ? read.data : undefined;
  }, [mac, name, refreshKnown]);
  useEffect(() => void look(), [look]);
  return { setup, error, looking, look };
}

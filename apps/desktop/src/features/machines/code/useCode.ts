import type { MachineCode } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';

/** Where a machine's projects have their code and how it stands, on each `look`; what was read stays meanwhile. */
export function useCode(name: string, also: string | undefined) {
  const { mac } = usePlace();
  const [code, setCode] = useState<MachineCode>();
  const [error, setError] = useState<string>();
  const [looking, setLooking] = useState(true);
  const look = useCallback(async () => {
    setLooking(true);
    setError(undefined);
    const read = await askMac(mac, 'machines.code', { name, also });
    if (read.ok) setCode(read.data);
    else setError(read.error.message);
    setLooking(false);
  }, [mac, name, also]);
  useEffect(() => void look(), [look]);
  return { code, error, looking, look };
}

import type { CodeHost, MachineCode } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';

/**
 * Where a machine's projects have their code and how it stands, on each `look`; what was read stays
 * meanwhile. `signOut` and `nameCommits` change it, look again, and say why when they could not.
 */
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
  const signOut = async (host: NonNullable<CodeHost['id']>) => {
    const answer = await askMac(mac, 'machines.code.out', { name, host });
    await look();
    return answer.ok ? undefined : answer.error.message;
  };
  const nameCommits = async (as: string, email: string) => {
    const answer = await askMac(mac, 'machines.code.commits', { name, as, email });
    if (!answer.ok) return answer.error.message;
    await look();
    return undefined;
  };
  return { code, error, looking, look, signOut, nameCommits };
}

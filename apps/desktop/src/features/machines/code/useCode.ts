import type { CodeHost, MachineCode } from '@mesa/core';
import { useCallback, useEffect, useEffectEvent, useState } from 'react';
import { usePlace } from '@/lib/place/usePlace';
import { askMac } from '../askMac';

/**
 * Where a machine's projects have their code and how it stands, on each `look`; what was read stays
 * meanwhile. `signOut`, `choose` and `nameCommits` change it, look again, and say why when they could not.
 */
export function useCode(
  name: string,
  also?: string | undefined,
  /** What was read the first time. */
  onFirst?: (read: MachineCode) => void,
) {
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
    return read.ok ? read.data : undefined;
  }, [mac, name, also]);
  const first = useEffectEvent((read: MachineCode | undefined) => read && onFirst?.(read));
  useEffect(() => {
    let left = false;
    void look().then((read) => left || first(read));
    return () => {
      left = true;
    };
  }, [look]);
  const signOut = async (host: NonNullable<CodeHost['id']>, account?: string) => {
    const answer = await askMac(mac, 'machines.code.out', { name, host, account });
    await look();
    return answer.ok ? undefined : answer.error.message;
  };
  const choose = async (project: string, account: string) => {
    const answer = await askMac(mac, 'machines.code.use', { name, project, account });
    if (!answer.ok) return answer.error.message;
    await look();
    return undefined;
  };
  const nameCommits = async (as: string, email: string) => {
    const answer = await askMac(mac, 'machines.code.commits', { name, as, email });
    if (!answer.ok) return answer.error.message;
    await look();
    return undefined;
  };
  return { code, error, looking, look, signOut, choose, nameCommits };
}

import type { OwnCopyDiff } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';

/**
 * An own copy beside the library's text, read again on `again`; never one from an earlier read. `toUse`
 * compares with the text this Mac uses and not with what is at the host.
 */
export function useOwnCopyDiff(skill: string, toUse = false) {
  const call = useCall();
  const [diff, setDiff] = useState<OwnCopyDiff>();
  const [error, setError] = useState<string>();
  const again = useCallback(async () => {
    setDiff(undefined);
    const result = await call('library.diff', { skill, toUse });
    if (result.ok) setDiff(result.data);
    else setError(result.error.message);
  }, [call, skill, toUse]);
  useEffect(() => void again(), [again]);
  return { diff, error, setError, again };
}

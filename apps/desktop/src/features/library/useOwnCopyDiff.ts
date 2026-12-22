import type { OwnCopyDiff } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import { useCall } from '@/lib/useCommand';

/** An own copy beside the library's text, read again on `again`; never one from an earlier read. */
export function useOwnCopyDiff(skill: string) {
  const call = useCall();
  const [diff, setDiff] = useState<OwnCopyDiff>();
  const [error, setError] = useState<string>();
  const again = useCallback(async () => {
    setDiff(undefined);
    const result = await call('library.diff', { skill });
    if (result.ok) setDiff(result.data);
    else setError(result.error.message);
  }, [call, skill]);
  useEffect(() => void again(), [again]);
  return { diff, error, setError, again };
}

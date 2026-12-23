import { useCallback, useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { CallArgs, DataOf } from '@/lib/client';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';

type Check = 'library.proposeBotCheck' | 'library.proposeNoteCheck';

/**
 * What `given` would send, read again a moment after it changes and on `again`. The last look stays
 * while the next is read; `fresh` says that it is the one of what is given now.
 */
export function useProposalLook<K extends Check>(name: K, ...given: CallArgs<K>) {
  const call = useCall();
  const [looks, setLooks] = useState(0);
  const [read, setRead] = useState<{ of: string; look: DataOf<K> }>();
  const [error, setError] = useState<string>();
  const wanted = JSON.stringify([given, looks]);
  const asked = useDebouncedValue(wanted, 200);
  useEffect(() => {
    let current = true;
    void call(name, ...(JSON.parse(asked)[0] as CallArgs<K>)).then((reply) => {
      if (!current) return;
      if (reply.ok) setRead({ of: asked, look: reply.data });
      else setError(reply.error.message);
    });
    return () => {
      current = false;
    };
  }, [call, name, asked]);
  return {
    look: read?.look,
    fresh: read?.of === wanted,
    error,
    setError,
    again: useCallback(() => setLooks((n) => n + 1), []),
  };
}

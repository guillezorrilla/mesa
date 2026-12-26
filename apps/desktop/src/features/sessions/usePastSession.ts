import type { TreeRow } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';

/**
 * Session `id` that the board left out: archived, or over for a day. Undefined until it was looked
 * for, and then with no `row` when no record of it is left.
 */
export function usePastSession(id: string | undefined): { row?: TreeRow } | undefined {
  const call = useCall();
  const [read, setRead] = useState<{ id: string; row?: TreeRow }>();
  useEffect(() => {
    if (!id) return;
    let left = false;
    void call('sessions.past').then((result) => {
      if (left) return;
      const row = result.ok ? result.data.find((one) => one.id === id) : undefined;
      setRead({ id, ...(row ? { row } : {}) });
    });
    return () => {
      left = true;
    };
  }, [id, call]);
  return read && read.id === id ? read : undefined;
}

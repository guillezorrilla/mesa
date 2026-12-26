import type { Result } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import type { WouldMake } from '@/lib/client/company/library';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';

type Would = Pick<WouldMake, 'account' | 'repository'>;
type Said = { would?: Would; error?: string };

/**
 * Which account a press would use and which repository it would make, asked a moment after `key`, what is
 * filled in, stops changing; nothing is made. None until that is known of what is there now.
 */
export function useWouldMake(key: string, ask: () => Promise<Result<Would>>): Said | undefined {
  const settled = useDebouncedValue(key, 400);
  const [said, setSaid] = useState<Said & { key: string }>();
  const asking = useEffectEvent(ask);
  useEffect(() => {
    if (!settled) return;
    let here = true;
    void asking().then((result) => {
      if (!here) return;
      setSaid({
        key: settled,
        ...(result.ok ? { would: result.data } : { error: result.error.message }),
      });
    });
    return () => {
      here = false;
    };
  }, [settled]);
  return said && said.key === key ? said : undefined;
}

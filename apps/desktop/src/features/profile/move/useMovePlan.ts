import type { MovePlan } from '@mesa/core';
import { useCallback, useEffect, useState } from 'react';
import type { MoveChoice } from '@/lib/client/moves';
import { useCall } from '@/lib/useCommand';

/** So a name or a path being typed is not looked up letter by letter. */
const SETTLE_MS = 250;

/**
 * What the move of `choice` would do, read again whenever the choice changes. The last plan stays
 * while the next is read; `ready` says that the plan is the one of this choice.
 */
export function useMovePlan(choice: MoveChoice | undefined) {
  const call = useCall();
  const key = choice && JSON.stringify(choice);
  const [round, setRound] = useState(0);
  const [read, setRead] = useState<{ of?: string; plan?: MovePlan; error?: string }>({});
  const of = key && `${round} ${key}`;
  useEffect(() => {
    if (!key) return;
    let current = true;
    const timer = setTimeout(async () => {
      const result = await call('moves.plan', JSON.parse(key) as MoveChoice);
      if (!current) return;
      setRead((last) =>
        result.ok
          ? { of, plan: result.data }
          : { of, plan: last.plan, error: result.error.message },
      );
    }, SETTLE_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [call, key, of]);
  const mine = of !== undefined && read.of === of;
  return {
    plan: of ? read.plan : undefined,
    error: mine ? read.error : undefined,
    ready: mine && !read.error,
    again: useCallback(() => setRound((last) => last + 1), []),
  };
}

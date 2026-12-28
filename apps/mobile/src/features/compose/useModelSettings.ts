import type { CallResult } from '@mesa/core/phone';
import { useIsFocused } from 'expo-router';
import { startTransition, useActionState, useEffect, useOptimistic } from 'react';
import { SLOW_MS } from '../mac/slowCall';
import { type MacRead, tryCall } from '../mac/tryCall';
import { useMac } from '../mac/useMac';

type Change = { model: string; since?: string } | { effort: string };

/** Serialize confirmations and refreshes. Only the write blocks sending a new turn. */
export function useModelSettings(id: string, turn?: string) {
  const link = useMac();
  const focused = useIsFocused();
  const [changing, setChanging] = useOptimistic(false);
  const [answer, dispatch, pending] = useActionState(
    async (_: MacRead<CallResult<'settings'>>, change: Change | undefined) =>
      tryCall(link, () =>
        !change
          ? link.read({ method: 'settings', id })
          : 'since' in change && change.since
            ? link.call(
                { method: 'restart-model', id, model: change.model, since: change.since },
                SLOW_MS,
              )
            : link.call({ method: 'set-settings', id, ...change }, SLOW_MS),
      ),
    {},
  );
  useEffect(() => {
    if (focused && turn !== undefined) startTransition(() => dispatch(undefined));
  }, [focused, turn, dispatch]);
  const ask = (change?: Change) =>
    startTransition(() => {
      if (change) setChanging(true);
      dispatch(change);
    });
  return { ...answer, ask, changing, pending: changing || (pending && !answer.result) };
}

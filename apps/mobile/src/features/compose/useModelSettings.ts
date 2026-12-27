import type { CallResult } from '@mesa/core/phone';
import { startTransition, useActionState } from 'react';
import { useOnFocus } from '@/lib/useOnFocus';
import { type MacRead, tryCall } from '../mac/tryCall';
import { useMac } from '../mac/useMac';

type Change = { model: string } | { effort: string };

/** Only display confirmed choices. A timed-out write may have applied, so reread before retry. */
export function useModelSettings(id: string) {
  const link = useMac();
  const [answer, dispatch, pending] = useActionState(
    async (_: MacRead<CallResult<'settings'>>, change: Change | undefined) =>
      tryCall(link, () =>
        change
          ? link.call({ method: 'set-settings', id, ...change })
          : link.read({ method: 'settings', id }),
      ),
    {},
  );
  const ask = (change?: Change) => startTransition(() => dispatch(change));
  useOnFocus(() => ask());
  return { ...answer, ask, pending };
}

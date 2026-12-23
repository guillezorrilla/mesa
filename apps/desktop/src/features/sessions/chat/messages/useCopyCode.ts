import { useCallback } from 'react';
import { said } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';

/** Copies a message's code. Stable, so a row that did not change does not draw again. */
export function useCopyCode() {
  const platform = usePlatform();
  const { act } = useAct();
  return useCallback(
    (code: string) =>
      void act(async () => {
        await platform.clipboard.write(code);
        return said('Code copied');
      }),
    [act, platform],
  );
}

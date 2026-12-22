import { useCallback } from 'react';
import { said } from '@/components/Toast';
import { usePlatform } from '@/lib/MesaRoot';
import { useAct } from '@/lib/useAct';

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

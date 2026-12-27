import { useEffect, useEffectEvent } from 'react';

/** Asks the Mac at once when a screen starts from a kept answer, and again when `mac` changes. */
export function useAskKept(kept: boolean, ask: () => void, mac?: unknown) {
  const onShown = useEffectEvent(() => {
    if (kept) ask();
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: another Mac's kept answer is asked again too
  useEffect(() => onShown(), [mac]);
}

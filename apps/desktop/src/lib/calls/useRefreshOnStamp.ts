import { useEffect, useEffectEvent, useRef } from 'react';

/** Runs `refresh` each time `stamp` changes after the first render: a panel's read again. */
export function useRefreshOnStamp(stamp: string | number, refresh: () => unknown) {
  const seen = useRef(stamp);
  const reread = useEffectEvent(() => void refresh());
  useEffect(() => {
    if (stamp !== seen.current) reread();
    seen.current = stamp;
  }, [stamp]);
}

import { useEffect, useState } from 'react';

/**
 * `latest`, but as it was while the pointer is over it (`enter` until `leave`), so no row moves from
 * under a click; `waits` when a newer one is there. What the person did there themselves goes
 * `through`: its answer shows, then it holds again.
 */
export function useHeld<T>(latest: T | undefined) {
  const [over, setOver] = useState(false);
  const [letsIn, setLetsIn] = useState(false);
  const [held, setHeld] = useState<{ value: T }>();
  // While rendering, as the pointer may be there before the first rows are.
  if (over && !letsIn && !held && latest !== undefined) setHeld({ value: latest });
  const leave = () => {
    setOver(false);
    setHeld(undefined);
  };
  // Hidden, it lets go, as no pointer leaves it then.
  useEffect(
    () => () => {
      setOver(false);
      setHeld(undefined);
    },
    [],
  );
  return {
    shown: held ? held.value : latest,
    waits: held !== undefined && JSON.stringify(held.value) !== JSON.stringify(latest),
    enter: () => setOver(true),
    leave,
    through: async (read: () => Promise<unknown>) => {
      setLetsIn(true);
      setHeld(undefined);
      await read();
      setLetsIn(false);
    },
  };
}

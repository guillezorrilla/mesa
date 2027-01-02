import { useEffect, useEffectEvent, useState } from 'react';
import { useOptional } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';

/** How often a group with a turn under way is looked at: what a turn leads to starts just after its hook. */
const LOOK_MS = 2_000;
/** How many more messages each ask for older ones brings. */
const PAGE = 200;

/** The chat `id` of a group with what was said in it, read again at each hook event and while a turn runs. */
export function useGroup(id: string) {
  const [count, setCount] = useState<number>();
  const group = useOptional('bots.groupShow', { id, count });
  // While older ones are read, what there was stays on the screen.
  const [shown, setShown] = useState(group.data);
  if (group.data && group.data !== shown) setShown(group.data);
  useSessionEvents(() => void group.refresh());
  const look = useEffectEvent(() => void group.refresh());
  const data = group.data ?? shown;
  const runs = Boolean(data?.open.length);
  useEffect(() => {
    if (!runs) return;
    const timer = window.setInterval(() => look(), LOOK_MS);
    return () => window.clearInterval(timer);
  }, [runs]);
  return {
    ...group,
    data,
    older: () => setCount((data?.messages.length ?? 0) + PAGE),
  };
}

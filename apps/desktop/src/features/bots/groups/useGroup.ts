import { useEffect, useEffectEvent } from 'react';
import { useOptional } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';

/** How often a group with a turn under way is looked at: what a turn leads to starts just after its hook. */
const LOOK_MS = 2_000;

/** The group `id` with what was said in it, looked at again at each hook event and while a turn runs. */
export function useGroup(id: string) {
  const group = useOptional('bots.groupShow', { id });
  useSessionEvents(() => void group.refresh());
  const look = useEffectEvent(() => void group.refresh());
  const runs = Boolean(group.data?.open.length);
  useEffect(() => {
    if (!runs) return;
    const timer = window.setInterval(() => look(), LOOK_MS);
    return () => window.clearInterval(timer);
  }, [runs]);
  return group;
}

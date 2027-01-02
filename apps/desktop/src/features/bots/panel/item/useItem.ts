import { useEffect, useEffectEvent } from 'react';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';

/**
 * One item, read again as sessions change and marked as seen while it shows. `refresh` reads the
 * bot's work with it, which `refreshWork` does.
 */
export function useItem(id: string, refreshWork: () => Promise<unknown>) {
  const { data: item, error, refresh: read } = useCommand('bots.item', { id });
  const call = useCall();
  const refresh = async () => void (await Promise.all([read(), refreshWork()]));
  useSessionEvents(() => void read());
  // Seen once shown, and again when something new happened while it shows.
  const see = useEffectEvent(async () => {
    const seen = await call('bots.itemSeen', { id });
    if (seen.ok) await refresh();
  });
  const unread = item?.unread;
  useEffect(() => {
    if (unread) void see();
  }, [unread]);
  return { item, error, refresh };
}

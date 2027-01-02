import type { BotItems } from '@mesa/core';
import { useEffect, useEffectEvent } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { openItems } from './home/homeGroups';

const EVERY = 5 * 60_000;

/**
 * Asks GitHub or Bitbucket, while the panel shows, what became of the pull requests that fix the
 * bot's findings. One that cannot be read keeps what was last known.
 */
export function useFixes(name: string, items: BotItems | undefined, refresh: () => Promise<void>) {
  const call = useCall();
  const undecided = !!items && openItems(items).some(({ fixPending }) => fixPending);
  const read = useEffectEvent(async () => {
    const answer = await call('bots.itemFixes', { name });
    if (answer.ok) await refresh();
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: another bot is read at once
  useEffect(() => {
    if (!undecided) return;
    void read();
    const timer = setInterval(() => void read(), EVERY);
    return () => clearInterval(timer);
  }, [undecided, name]);
}

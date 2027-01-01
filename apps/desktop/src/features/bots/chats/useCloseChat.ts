import { useRun } from '@/lib/calls/useCommand';
import { useBotsContext } from '../useBots';

/** Closes a separate chat, by its session's id; a refusal is toasted. */
export function useCloseChat() {
  const run = useRun();
  const bots = useBotsContext();
  return async (id: string) => {
    if (await run('bots.chatClose', { id })) await bots?.refresh();
  };
}

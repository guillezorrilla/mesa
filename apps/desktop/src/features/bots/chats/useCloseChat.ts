import { useToast } from '@/components/status/Toast';
import { useRun } from '@/lib/calls/useCommand';
import { useBotsContext } from '../useBots';

/** Closes separate chats, by their sessions' ids, and gives those that stay open; a refusal is toasted. */
export function useCloseChats() {
  const run = useRun();
  const toast = useToast();
  const bots = useBotsContext();
  return async (ids: readonly string[]): Promise<readonly string[]> => {
    const [only] = ids;
    if (only && ids.length === 1) {
      const closed = await run('bots.chatClose', { id: only });
      if (closed) await bots?.refresh();
      return closed ? [] : ids;
    }
    const reply = await run('bots.chatsClose', { ids });
    if (!reply) return ids;
    await bots?.refresh();
    const open = reply.items.flatMap((each) => (each.ok ? [] : [each]));
    if (open[0])
      toast(
        open.length === 1
          ? open[0].error.message
          : `${open.length} chats stay open. ${open[0].error.message}`,
      );
    return open.map((each) => each.session);
  };
}

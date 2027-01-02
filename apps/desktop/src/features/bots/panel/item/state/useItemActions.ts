import type { Bot, BotItem, ItemsChanged } from '@mesa/core';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { botLabel } from '../../../botName';
import { askNews } from '../talk/askNews';

/** What a person does to an item with one press; `refresh` reads it again after a change. */
export function useItemActions(bot: Bot, id: string, refresh: () => Promise<void>) {
  const run = useRun();
  const { act, acting } = useAct();
  const change = (made: () => Promise<BotItem | ItemsChanged | undefined>) =>
    void act(async () => {
      if (await made()) await refresh();
      return undefined;
    });
  return {
    acting,
    kind: (kind: 'finding' | 'planned') => change(() => run('bots.itemKind', { id, kind })),
    move: (state: string, unanswered?: boolean) =>
      change(() => run('bots.itemState', { id, state, unanswered })),
    /** Puts it aside for `days`, or brings it back with none. */
    snooze: (days?: number) => change(() => run('bots.itemsSnooze', { ids: [id], days })),
    check: () =>
      void act(async () => {
        const sent = await run('bots.itemCheck', { id });
        const text = `${botLabel(bot.name)} is checking it again and answers in Home chat.`;
        return sent && (askNews(sent) ?? { text, tone: 'confirmation' });
      }),
  };
}

export type ItemActions = ReturnType<typeof useItemActions>;

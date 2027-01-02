import type { BotItem, ItemGroup, ItemsChanged, Result } from '@mesa/core';
import { useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useCall } from '@/lib/calls/useCommand';
import type { ItemPlace } from '@/lib/client/bots/botWork';
import { HOME_GROUPS, SNOOZED } from '../home/homeGroups';
import { homeItems } from '../home/homeItems';
import type { BotWork } from '../useBotWork';

/** An item that stayed as it was, and why. */
export type Unchanged = { item: BotItem; why: string };
/** How picked items close: as done, or as cancelled. */
export type Close = 'done' | 'cancelled';

const WITH_OTHERS = 'Cancelled together with others';

/** Why each of `ids` did not change, by its id. */
function refusals(ids: readonly string[], reply: Result<ItemsChanged>) {
  if (!reply.ok) return new Map(ids.map((id) => [id, reply.error.message]));
  const each = 'items' in reply.data ? reply.data.items : [];
  return new Map(each.flatMap((one) => (one.ok ? [] : [[one.id, one.error.message] as const])));
}

/**
 * The open items of Home to select from, those selected, and what is done to them together. One that
 * asks the person something is closed only once they said so; one that fails stays selected.
 */
export function usePickItems(work: BotWork, only: readonly ItemGroup[]) {
  const call = useCall();
  const { act, acting } = useAct();
  const [picked, setPicked] = useState<readonly string[]>([]);
  const [failed, setFailed] = useState<readonly Unchanged[]>([]);
  /** The close that waits for a word on the items that ask something. */
  const [closing, setClosing] = useState<Close>();
  const shown = homeItems(work, only);
  const groups = [
    ...HOME_GROUPS.flatMap(([group, name]) =>
      group === 'closed' ? [] : [{ name, items: shown[group] }],
    ),
    { name: SNOOZED, items: shown.snoozed },
  ].filter(({ items }) => items.length > 0);
  const items = groups.flatMap((group) => group.items);
  // One that closed meanwhile is no longer picked.
  const chosen = items.filter(({ id }) => picked.includes(id));
  const change = (on: readonly BotItem[], made: (ids: string[]) => Promise<Result<ItemsChanged>>) =>
    void act(async () => {
      const ids = on.map(({ id }) => id);
      const why = refusals(ids, await made(ids));
      const left = on.flatMap((item) => {
        const said = why.get(item.id);
        return said === undefined ? [] : [{ item, why: said }];
      });
      setFailed(left);
      setPicked((all) => all.filter((id) => !ids.includes(id) || why.has(id)));
      await work.refresh();
      return undefined;
    });
  const end = (on: readonly BotItem[], how: Close, unanswered?: boolean) => {
    setClosing(undefined);
    const reason = how === 'cancelled' ? WITH_OTHERS : undefined;
    if (on.length) change(on, (ids) => call('bots.itemsClose', { ids, reason, unanswered }));
  };
  const asking = chosen.filter(({ needs }) => needs.length > 0);
  return {
    acting,
    groups,
    chosen,
    asking,
    failed,
    closing,
    set: (ids: readonly string[], on: boolean) => {
      setFailed([]);
      setPicked((all) => [...all.filter((id) => !ids.includes(id)), ...(on ? ids : [])]);
    },
    move: (to: ItemPlace) => change(chosen, (ids) => call('bots.itemsMove', { ids, to })),
    /** Puts them aside for `days`, or brings them back with none. */
    snooze: (days?: number) => change(chosen, (ids) => call('bots.itemsSnooze', { ids, days })),
    close: (how: Close) => (asking.length ? setClosing(how) : end(chosen, how)),
    /** What the person said of those that ask something: closed with the others, or left. */
    closeAll: () => closing && end(chosen, closing, true),
    closeOthers: () =>
      closing &&
      end(
        chosen.filter((item) => !asking.includes(item)),
        closing,
      ),
    keepOpen: () => setClosing(undefined),
  };
}
export type PickItems = ReturnType<typeof usePickItems>;

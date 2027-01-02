import type { PhoneBot, PhoneGroupMember } from '@mesa/core/phone';
import type { OnMac, RowFilter } from '../sessions/agentRows';

/** Search, project and Unread are session filters. The Mac picker applies to every list. */
export function visibleBots<T>(bots: OnMac<T>[], filter: RowFilter): OnMac<T>[] {
  if (filter.query || filter.project || filter.unreadOnly) return [];
  return bots.filter((bot) => !filter.mac || filter.mac === bot.mac);
}

/** An item's page, on what it asks: its gate `need`, where that is the one that was opened. */
export const itemTarget = (mac: string, item: string, need?: string) =>
  ({
    pathname: '/agents/bots/items/[item]',
    params: { mac, item, ...(need ? { need } : {}) },
  }) as const;

/**
 * Where a row opens: an item's page, and from a Mac with no item pages its gate or its session. A gate
 * id can be the same on two Macs. Keep the pairing on every hop, including Home chat.
 */
export function botTarget(
  mac: string,
  {
    id,
    number,
    gate,
    session,
  }: Partial<Pick<PhoneBot['needs'][number], 'id' | 'number' | 'gate' | 'session'>>,
) {
  if (id && number !== undefined) return itemTarget(mac, id);
  if (gate) return { pathname: '/agents/gates/[id]', params: { mac, id: gate } } as const;
  if (session) return { pathname: '/agents/[id]', params: { mac, id: session } } as const;
}

/** Where a bot of a group opens: what it asks, else its chat. */
export const memberTarget = (
  mac: string,
  { need, session }: Pick<PhoneGroupMember, 'need' | 'session'>,
) => botTarget(mac, need ?? { session });

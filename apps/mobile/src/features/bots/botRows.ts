import type { PhoneBot } from '@mesa/core/phone';
import type { OnMac, RowFilter } from '../sessions/agentRows';

/** Search, project and Unread are session filters. The Mac picker applies to both lists. */
export function visibleBots(bots: OnMac<PhoneBot>[], filter: RowFilter) {
  if (filter.query || filter.project || filter.unreadOnly) return [];
  return bots.filter((bot) => !filter.mac || filter.mac === bot.mac);
}

/** A gate id can be the same on two Macs. Keep the pairing on every hop, including Home chat. */
export function botTarget(
  mac: string,
  { gate, session }: Pick<PhoneBot['needs'][number], 'gate' | 'session'>,
) {
  if (gate) return { pathname: '/agents/gates/[id]', params: { mac, id: gate } } as const;
  if (session) return { pathname: '/agents/[id]', params: { mac, id: session } } as const;
}

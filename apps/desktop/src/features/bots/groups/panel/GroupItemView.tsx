import type { Bot } from '@mesa/core';
import { ItemView } from '../../panel/item/ItemView';
import { useBotWork } from '../../panel/useBotWork';
import type { BotSession, Bots } from '../../useBots';

/** An item of `bot`, one of the group's, in the place of the group's lists. */
export function GroupItemView(props: { bots: Bots; bot: Bot; id: string; onBack: () => void }) {
  const sessions = props.bots.sessions.filter((row): row is BotSession => row.managed);
  const work = useBotWork(props.bot, sessions);
  return (
    <ItemView bots={props.bots} work={work} id={props.id} back="the group" onBack={props.onBack} />
  );
}

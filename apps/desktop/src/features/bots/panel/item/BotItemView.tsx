import type { Bot } from '@mesa/core';
import type { BotSession, Bots } from '../../useBots';
import { useBotWork } from '../useBotWork';
import { ItemView } from './ItemView';
import type { ItemSteps } from './itemSteps';

/** An item of `bot` in the place of a list that is not the bot's panel: `back` names that one. */
export function BotItemView(props: {
  bots: Bots;
  bot: Bot;
  id: string;
  steps?: ItemSteps;
  back: string;
  onBack: () => void;
}) {
  const sessions = props.bots.sessions.filter((row): row is BotSession => row.managed);
  const work = useBotWork(props.bot, sessions);
  return (
    <ItemView
      bots={props.bots}
      work={work}
      id={props.id}
      steps={props.steps}
      back={props.back}
      onBack={props.onBack}
    />
  );
}

import { useBotsContext } from '../useBots';
import { BotAvatar } from './BotAvatar';

/** The small avatar of a bot beside what is its own: by its name, or a session of it; else nothing. */
export function BotMark(props: { bot?: string; session?: string }) {
  const bots = useBotsContext();
  const bot = props.bot ? bots?.named(props.bot) : bots?.ofSession(props.session);
  if (!bot) return null;
  return (
    <span role="img" aria-label={`Bot ${bot.name}`} title={`Bot ${bot.name}`} className="flex">
      <BotAvatar avatar={bot.avatar} size={16} />
    </span>
  );
}

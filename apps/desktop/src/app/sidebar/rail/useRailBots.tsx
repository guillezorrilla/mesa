import { BotAvatar } from '@/features/bots/avatar/BotAvatar';
import { botActivity, neediestFirst } from '@/features/bots/botActivity';
import { botLabel } from '@/features/bots/botName';
import { useBotsContext } from '@/features/bots/useBots';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import type { RailItem } from './RailCapped';

/** The rail's bots, the ones that need the person first; one opens its chat. */
export function useRailBots(view: WorkspaceView): RailItem[] {
  const bots = useBotsContext();
  if (!bots) return [];
  const now = Date.now();
  const open = bots.ofSession(view.kind === 'session' ? view.id : undefined);
  const all = (bots.bots ?? []).map((bot) => ({
    bot,
    activity: botActivity(bot, bots.sessions, now),
  }));
  return neediestFirst(all).map(({ bot, activity }) => ({
    id: bot.id,
    mark: <BotAvatar avatar={bot.avatar} size={24} state={activity.state} />,
    label: botLabel(bot.name),
    line: activity.line,
    current: open?.id === bot.id,
    open: () => void bots.openChat(bot.name),
  }));
}

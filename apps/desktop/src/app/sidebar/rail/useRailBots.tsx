import { Kbd } from '@/components/text/Kbd';
import { BotAvatar } from '@/features/bots/avatar/BotAvatar';
import { neediestFirst, withActivity } from '@/features/bots/botActivity';
import { botLabel } from '@/features/bots/botName';
import { useBotNumbers } from '@/features/bots/places/useBotKeys';
import { useBotUnread } from '@/features/bots/unread/useBotUnread';
import { useBotsContext } from '@/features/bots/useBots';
import { useNow } from '@/lib/time/useNow';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import type { RailItem } from './RailCapped';

/** The rail's bots, the ones that need the person first; one opens its chat. */
export function useRailBots(view: WorkspaceView): RailItem[] {
  const now = useNow();
  const bots = useBotsContext();
  const unread = useBotUnread();
  const numbers = useBotNumbers(bots);
  if (!bots) return [];
  const open = bots.ofSession(view.kind === 'session' ? view.id : undefined);
  const all = withActivity(bots.bots ?? [], bots.sessions, now);
  return neediestFirst(all).map(({ bot, activity }) => ({
    id: bot.id,
    mark: numbers.has(bot.id) ? (
      <Kbd>{numbers.get(bot.id)}</Kbd>
    ) : (
      <BotAvatar avatar={bot.avatar} size={24} state={activity.state} unread={unread(activity)} />
    ),
    label: unread(activity) ? `${botLabel(bot.name)}, unread` : botLabel(bot.name),
    line: activity.line,
    unread: unread(activity),
    current: open?.id === bot.id,
    open: () => void bots.openChat(bot.name),
  }));
}

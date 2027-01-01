import { useUnreadContext } from '@/features/sessions/useUnread';
import type { BotActivity } from '../botActivity';

/** Whether a bot's chat, or a separate chat, worker or Slack thread under it, is Unread. */
export function useBotUnread() {
  const marks = useUnreadContext();
  return ({ home, chats, workers, threads }: BotActivity) =>
    [home, ...chats, ...workers, ...threads].some(
      (row) => row !== undefined && marks?.unread(row) === true,
    );
}

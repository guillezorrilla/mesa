import { useUnreadContext } from '@/features/sessions/useUnread';
import type { BotActivity } from '../botActivity';

/** Whether a bot's chat, or a worker or Slack thread under it, is Unread. */
export function useBotUnread() {
  const marks = useUnreadContext();
  return ({ home, workers, threads }: BotActivity) =>
    [home, ...workers, ...threads].some((row) => row !== undefined && marks?.unread(row) === true);
}

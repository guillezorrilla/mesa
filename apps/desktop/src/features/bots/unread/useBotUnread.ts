import { useUnreadContext } from '@/features/sessions/useUnread';
import { type BotActivity, sessionsOf } from '../botActivity';

/** Whether a bot's chat, or a separate chat, worker or Slack thread under it, is Unread. */
export function useBotUnread() {
  const marks = useUnreadContext();
  return (activity: BotActivity) => sessionsOf(activity).some((row) => marks?.unread(row) === true);
}

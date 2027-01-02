import type { Message } from '@/components/status/Toast';
import type { Asked } from '@/lib/client/bots/botWork';

/** What the person must know of a message sent to a bot's Home: a warning, or that it waits. */
export const askNews = ({ warning, waiting }: Asked): Message | undefined => {
  if (warning) return { text: warning, tone: 'alert' };
  if (waiting)
    return { text: 'The bot will receive your question when it resumes.', tone: 'confirmation' };
  return undefined;
};

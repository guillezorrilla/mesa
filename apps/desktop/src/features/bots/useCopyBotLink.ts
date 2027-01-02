import { type BotLink, botUri } from '@mesa/core/browser';
import { useRun } from '@/lib/calls/useCommand';
import { useCopyText } from '@/lib/calls/useCopyText';

/** Copies a link that opens a bot, a group or an item in this profile's Mesa. */
export function useCopyBotLink() {
  const run = useRun();
  const copy = useCopyText();
  return async (to: BotLink) => {
    const info = await run('profile.get');
    if (info) await copy(botUri(to, info.profile), 'link');
  };
}

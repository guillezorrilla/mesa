import { mentioned } from '@mesa/core/browser';
import type { Message } from '@/components/status/Toast';
import { botLabel } from '@/features/bots/botName';
import { useBotsContext } from '@/features/bots/useBots';
import { useCall } from '@/lib/calls/useCommand';

/**
 * Asks each bot a prompt sent to session `id` mentions, as `mesa bots ask` does, and says which;
 * a bot whose own Home or separate chat it was sent to has it already.
 */
export function useAskMentioned() {
  const call = useCall();
  const context = useBotsContext();
  return async (id: string, prompt: string): Promise<Message | undefined> => {
    const at = context?.sessions.find((row) => row.id === id);
    const own = at?.managed && (at.home || at.botChat) ? at.bot : undefined;
    const others = mentioned(prompt, context?.bots ?? []).filter(({ name }) => name !== own);
    if (!others.length) return undefined;
    const said = await Promise.all(
      others.map(async ({ name }) => {
        const asked = await call('bots.ask', { name, text: prompt });
        const bot = botLabel(name);
        if (!asked.ok)
          return { alert: true, text: `${bot} was not asked: ${asked.error.message}.` };
        const { waiting, warning } = asked.data;
        if (waiting === 'paused')
          return { alert: false, text: `${bot} is paused: it gets this once you resume it.` };
        return {
          alert: Boolean(warning),
          text: `Asked ${bot} too.${warning ? ` ${warning}` : ''}`,
        };
      }),
    );
    return {
      text: said.map(({ text }) => text).join(' '),
      tone: said.some(({ alert }) => alert) ? 'alert' : 'confirmation',
    };
  };
}

import type { BotLink } from '@mesa/core/browser';
import type { useCall } from '@/lib/calls/useCommand';
import type { WorkspaceView } from '@/lib/window/workspaceView';

/** Where a link of the bots leads: a view, the settings of a bot with no chat yet, or why nowhere. */
export type BotDestination = { view: WorkspaceView } | { settings: string } | { gone: string };

const WORDS = { bot: 'bot', 'bot-group': 'group', 'bot-item': 'item' } as const;
const gone = (kind: BotLink['kind']) => ({
  gone: `This ${WORDS[kind]} is gone: it was removed, or it was never in the active profile.`,
});

/** Reads where `link` leads. It starts and wakes nothing: a bot's chat opens as it is. */
export async function botDestination(
  call: ReturnType<typeof useCall>,
  { kind, id }: BotLink,
): Promise<BotDestination> {
  const failed = ({ error }: { error: { code: string; message: string } }) =>
    error.code === 'not_found' ? gone(kind) : { gone: error.message };
  if (kind === 'bot-group') {
    const all = await call('bots.groups');
    if (!all.ok) return failed(all);
    const found = all.data.groups.some((group) => group.chats.some((chat) => chat.id === id));
    return found ? { view: { kind, id } } : gone(kind);
  }
  if (kind === 'bot-item') {
    const item = await call('bots.item', { id });
    if (!item.ok) return failed(item);
    const { bot } = item.data;
    return bot && item.data.id === id
      ? { view: { kind: 'needs-you', item: { bot, id } } }
      : gone(kind);
  }
  const all = await call('bots.list');
  if (!all.ok) return failed(all);
  const bot = all.data.find((each) => each.id === id);
  if (!bot) return gone(kind);
  const shown = await call('bots.show', { name: bot.name });
  if (!shown.ok) return failed(shown);
  const { home } = shown.data;
  return home ? { view: { kind: 'session', id: home } } : { settings: id };
}

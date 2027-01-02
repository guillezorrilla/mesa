import { parseProfileLink, profileLink } from '../links/profile-link.js';

/** What of the bots a link can open: a bot, a group or one of its chats, or a bot's item, by its id. */
export type BotLink = { kind: 'bot' | 'bot-group' | 'bot-item'; id: string };

/** Profile-qualified navigation to it (rust/mesa-core/src/bots/link.rs writes the same). */
export const botUri = ({ kind, id }: BotLink, profile: string) => profileLink(kind, [id], profile);

/** An exact destination of the bots, or null for malformed/other links; never selects a profile. */
export function parseBotUri(value: string): (BotLink & { profile?: string }) | null {
  for (const kind of ['bot', 'bot-group', 'bot-item'] as const) {
    const link = parseProfileLink(value, kind);
    const [id, ...more] = link?.parts ?? [];
    if (!link || !id || more.length) continue;
    const { profile } = link.query;
    return { kind, id, ...(profile ? { profile } : {}) };
  }
  return null;
}

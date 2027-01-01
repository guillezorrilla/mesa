import type { BotGroup } from '@mesa/core';
import { mentioned } from '@/features/sessions/mention/mentions';
import { botLabel } from '../botName';

export const EVERYONE = 'everyone';

/** Whom `text` names of the group: everyone, some of its bots, or nobody. */
export function namedIn(text: string, group: Pick<BotGroup, 'members'>): string[] {
  const names = [EVERYONE, ...group.members].map((name) => ({ name }));
  const all = mentioned(text, names).map(({ name }) => name);
  return all.includes(EVERYONE) ? [EVERYONE] : all;
}

/** Bots by name as words: "Scout, Reef and Gull". */
export const listed = (names: readonly string[]) => {
  const words = names.map((name) => (name === EVERYONE ? 'everyone' : botLabel(name)));
  return words.length < 2
    ? (words[0] ?? '')
    : `${words.slice(0, -1).join(', ')} and ${words.at(-1)}`;
};

/** Who answers `text`, as the composer says it. */
export function audience(text: string, group: BotGroup): string {
  const named = namedIn(text, group);
  const to = named.length ? named : group.replies === EVERYONE ? [EVERYONE] : [group.lead ?? ''];
  if (to[0] === EVERYONE) return `Everyone answers, ${botLabel(group.lead ?? '')} last`;
  return `${listed(to)} ${to.length > 1 ? 'answer' : 'answers'}`;
}

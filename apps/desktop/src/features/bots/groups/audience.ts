import type { BotGroup } from '@mesa/core';
import { EVERYONE, listed, namedIn } from '@mesa/core/browser';
import { botLabel } from '../botName';

/** Who answers `text`, as the composer says it. */
export function audience(text: string, group: BotGroup): string {
  const named = namedIn(text, group);
  const to = named.length ? named : group.replies === EVERYONE ? [EVERYONE] : [group.lead ?? ''];
  if (to[0] === EVERYONE) return `Everyone answers, ${botLabel(group.lead ?? '')} last`;
  return `${listed(to)} ${to.length > 1 ? 'answer' : 'answers'}`;
}

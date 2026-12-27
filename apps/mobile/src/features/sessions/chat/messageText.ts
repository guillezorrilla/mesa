import { runSentence, stepLabel } from '../../steps/stepWords';
import type { ChatItem } from '../chatItems';

export function messageText(item: ChatItem) {
  if (item.steps)
    return [
      runSentence(item.steps),
      ...item.steps.map((step) => {
        const { verb, target } = stepLabel(step);
        return `${verb} ${target}`;
      }),
    ].join('\n');
  return item.segments
    .map(({ code, text }) => {
      if (!code) return text;
      let length = 3;
      for (const match of text.matchAll(/`+/g)) length = Math.max(length, match[0].length + 1);
      const fence = '`'.repeat(length);
      return [fence, text, fence].join('\n');
    })
    .join('\n\n');
}

export function footerText({ footer }: ChatItem) {
  if (!footer) return '';
  const { model, elapsedMs, usage } = footer;
  const tokens =
    (usage?.inputTokens ?? 0) +
    (usage?.outputTokens ?? 0) +
    (usage?.cacheReadTokens ?? 0) +
    (usage?.cacheCreationTokens ?? 0);
  const turn = [model, elapsedMs !== undefined && `${Math.round(elapsedMs / 100) / 10}s`]
    .filter(Boolean)
    .join(' · ');
  return [turn, tokens > 0 && `${tokens.toLocaleString()} tokens`].filter(Boolean).join('\n');
}

export function matches(
  items: ChatItem[],
  query: string,
  pinned: (key: string) => boolean,
  pinsOnly: boolean,
) {
  const term = query.trim().toLocaleLowerCase();
  if (!term && !pinsOnly) return [];
  return items.flatMap((item, index) => {
    if (pinsOnly && !pinned(item.key)) return [];
    const text = [messageText(item), item.commandOutput].filter(Boolean).join('\n');
    const at = text.toLocaleLowerCase().indexOf(term);
    if (at < 0) return [];
    const start = Math.max(0, at - 28);
    return [
      {
        index,
        preview:
          (start ? '...' : '') + text.slice(start, at + term.length + 70).replace(/\s+/g, ' '),
      },
    ];
  });
}

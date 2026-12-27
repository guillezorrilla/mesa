import type { ChatItem } from '../chatItems';
import { messageText } from './messageText';

type Turn = { key: string; index: number; prompt: string; reply?: string; at: string | null };

const preview = (item: ChatItem) => messageText(item).trim().replace(/\s+/g, ' ').slice(0, 180);

/** Index prompts in the live list. A tool run is part of a turn, never its reply. */
export function recentTurns(items: ChatItem[]) {
  const turns: Turn[] = [];
  for (const [index, item] of items.entries()) {
    const turn = turns.at(-1);
    if (item.from === 'you') {
      turns.push({ index, key: item.key, prompt: preview(item), at: item.at });
    } else if (turn && !item.steps) {
      turn.reply = preview(item);
    }
  }
  return turns.reverse();
}

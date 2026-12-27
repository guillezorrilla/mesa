import { inlineText } from '../../../components/markdown/markdownTree';
import type { ChatItem } from '../chatItems';
import { messageText } from './messageText';

type Turn = { key: string; index: number; prompt: string; reply?: string; at: string | null };

const line = (text: string) => text.trim().replace(/\s+/g, ' ').slice(0, 180);

function preview(item: ChatItem) {
  const text = line(messageText(item));
  return item.from === 'agent' ? inlineText(text) || text : text;
}

/** Index prompts in the live list. A tool run is part of a turn, never its reply. */
export function recentTurns(items: ChatItem[]) {
  const turns: Turn[] = [];
  for (const [index, item] of items.entries()) {
    // Local echoes include photo captions that may differ from the recorded prompt.
    if (item.sending !== undefined) continue;
    const turn = turns.at(-1);
    if (item.from === 'you') {
      turns.push({
        index,
        key: item.key,
        prompt: preview(item),
        at: item.at,
        reply: item.commandOutput && line(item.commandOutput),
      });
    } else if (turn && !item.steps) {
      turn.reply = preview(item);
    }
  }
  return turns.reverse();
}

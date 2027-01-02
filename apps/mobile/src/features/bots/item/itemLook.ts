import {
  entryParts,
  itemStatus,
  itemStatusLabel,
  linkName,
  type PhoneBotItem,
} from '@mesa/core/phone';

type Entry = PhoneBotItem['activity'][number];

const COLORS: Record<string, string> = {
  blocked: 'bg-state-waiting',
  running: 'bg-state-working',
  'at-work': 'bg-state-working',
  succeeded: 'bg-state-done',
  recovered: 'bg-state-done',
  fixed: 'bg-state-done',
  failed: 'bg-state-failed',
};

/** An item's state as the phone shows it: its word and its dot's colour. */
export function itemLook(item: PhoneBotItem) {
  const status = itemStatus(item);
  return { words: itemStatusLabel(status), color: COLORS[status] ?? 'bg-muted-foreground/40' };
}

/** An entry of an item's history in one line, and what was said with it. */
export function entryLine(entry: Entry) {
  const { parts, said } = entryParts(entry);
  const word = { item: 'this item', worker: entry.workerName ?? 'a worker' };
  const words = parts.map((part) => {
    if (typeof part === 'string') return part;
    return part.of === 'link' ? linkName(entry.url ?? 'a page') : word[part.of];
  });
  const line = words.join(' ');
  return { line: line.charAt(0).toUpperCase() + line.slice(1), said };
}

/** What the item asks that words or an option answer: the one that was `opened`, else the first. */
export function openAsk({ needs }: Pick<PhoneBotItem, 'needs'>, opened?: string) {
  const asks = needs.filter(
    (need) => need.id && (need.kind === 'gate' || need.kind === 'question'),
  );
  return asks.find(({ id }) => id === opened) ?? asks[0];
}

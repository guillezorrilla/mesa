import type { BotItem } from '@mesa/core';
import { shortAgo } from '@mesa/core/browser';
import { itemMark } from '../itemState';

/** An item in one line: its state, its number, its title, whether it has news, and its age. */
export function ItemRow({ item }: { item: BotItem }) {
  const { icon: Icon, ink, label } = itemMark(item);
  return (
    <li className="flex min-w-0 items-center gap-2 px-1.5 py-1.5 text-sm">
      <Icon role="img" aria-label={label} className={`size-4 shrink-0 ${ink}`} />
      <span className="shrink-0 font-mono text-muted-foreground text-xs">#{item.number}</span>
      <span className="min-w-0 flex-1 truncate" title={item.title}>
        {item.title}
      </span>
      {item.unread && (
        <span
          role="img"
          aria-label="New"
          className="size-1.5 shrink-0 rounded-full bg-state-working"
        />
      )}
      <time
        dateTime={item.closedAt ?? item.createdAt}
        className="shrink-0 text-muted-foreground text-xs tabular-nums"
      >
        {shortAgo(item.closedAt ?? item.createdAt, Date.now())}
      </time>
    </li>
  );
}

import type { BotItem } from '@mesa/core';
import { shortAgo } from '@mesa/core/browser';
import { useOpenItem } from '../../activity/openItem';
import { itemMark } from '../itemState';

/** An item in one line, which opens it: its state, its number and title, whether it has news, its age. */
export function ItemRow({ item }: { item: BotItem }) {
  const openItem = useOpenItem();
  const { icon: Icon, ink, label } = itemMark(item);
  const at = item.closedAt ?? item.createdAt;
  return (
    <li>
      <button
        type="button"
        data-testid="item-row"
        title={item.title}
        className="-mx-1.5 flex w-[calc(100%+0.75rem)] min-w-0 items-center gap-2 rounded-md px-1.5 py-1.5 text-left text-sm hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
        onClick={() => openItem?.(item.id)}
      >
        <Icon role="img" aria-label={label} className={`size-4 shrink-0 ${ink}`} />
        <span className="shrink-0 font-mono text-muted-foreground text-xs">#{item.number}</span>
        <span className="min-w-0 flex-1 truncate">{item.title}</span>
        {item.unread && (
          <span
            role="img"
            aria-label="New"
            className="size-1.5 shrink-0 rounded-full bg-state-working"
          />
        )}
        <time dateTime={at} className="shrink-0 text-muted-foreground text-xs tabular-nums">
          {shortAgo(at, Date.now())}
        </time>
      </button>
    </li>
  );
}

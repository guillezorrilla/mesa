import type { BotItem } from '@mesa/core';
import { AgoTime } from '@/components/figures/AgoTime';
import { useOpenItem } from '../../activity/openItem';
import { itemMark } from '../item/itemState';
import { HomeRow } from './HomeRow';

/**
 * An item in one line, which opens it: its state, its number and title, whether it has news, its
 * age, and under them what the session at work on it is `doing`.
 */
export function ItemRow({ item, doing }: { item: BotItem; doing?: string }) {
  const openItem = useOpenItem();
  const { icon: Icon, ink, label } = itemMark(item);
  return (
    <li>
      <HomeRow
        data-testid="item-row"
        mark={<Icon role="img" aria-label={label} className={ink} />}
        number={item.number}
        title={item.title}
        note={doing}
        quiet={item.group === 'closed'}
        onClick={() => openItem?.(item.id)}
      >
        {item.unread && (
          <span
            role="img"
            aria-label="New"
            className="size-1.5 shrink-0 rounded-full bg-foreground"
          />
        )}
        <AgoTime at={item.closedAt ?? item.createdAt} />
      </HomeRow>
    </li>
  );
}

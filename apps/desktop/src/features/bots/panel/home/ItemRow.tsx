import type { BotItem } from '@mesa/core';
import type { ReactNode } from 'react';
import { AgoTime } from '@/components/figures/AgoTime';
import { useNow } from '@/lib/time/useNow';
import { useOpenItem } from '../../activity/openItem';
import { UnreadDot } from '../../unread/UnreadDot';
import { findingNote } from '../item/fixWords';
import { itemMark } from '../item/itemState';
import { waitReason } from '../schedule/waitWords';
import { HomeRow } from './HomeRow';

/**
 * An item in one line, which opens it: its state, its number and title, whether it has news, its
 * age, and under them what the session at work on it is `doing` or what became of a finding.
 */
export function ItemRow({
  item,
  doing,
  owner,
}: {
  item: BotItem;
  doing?: string;
  /** Whose it is, in a list of several bots' items. */
  owner?: ReactNode;
}) {
  const openItem = useOpenItem();
  const now = useNow();
  const { icon: Icon, ink, label } = itemMark(item);
  return (
    <li>
      <HomeRow
        data-testid="item-row"
        mark={<Icon role="img" aria-label={label} className={ink} />}
        number={item.number}
        title={item.title}
        note={
          doing ??
          (item.waiting && waitReason(item.waiting, now)) ??
          (item.assignee ? 'Yours now' : findingNote(item, now))
        }
        quiet={item.group === 'closed'}
        onClick={() => openItem?.(item.id)}
      >
        {item.unread && <UnreadDot label="New" />}
        {owner}
        <AgoTime at={item.closedAt ?? item.createdAt} />
      </HomeRow>
    </li>
  );
}

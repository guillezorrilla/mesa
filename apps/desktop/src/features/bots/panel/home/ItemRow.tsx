import type { BotItem } from '@mesa/core';
import { waitReason } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { AgoTime } from '@/components/figures/AgoTime';
import { Checkbox } from '@/components/ui/checkbox';
import { useNow } from '@/lib/time/useNow';
import { useItemOrder, useOpenItem } from '../../activity/openItem';
import { UnreadDot } from '../../unread/UnreadDot';
import { findingNote } from '../item/finding/fixWords';
import { itemMark } from '../item/state/itemState';
import { HomeRow, RowValue } from './HomeRow';

/** Its tick, where several items are selected: the row sets that and opens nothing. */
type Pick = { on: boolean; set: (on: boolean) => void; disabled?: boolean };

/**
 * An item in one line, which opens it: its state, its number and title, whether it has news, its
 * age, and under them what the session at work on it is `doing` or what became of a finding.
 */
export function ItemRow({
  item,
  doing,
  owner,
  pick,
}: {
  item: BotItem;
  doing?: string;
  /** Whose it is, in a list of several bots' items. */
  owner?: ReactNode;
  pick?: Pick;
}) {
  const openItem = useOpenItem();
  const order = useItemOrder();
  const now = useNow();
  const { icon: Icon, ink, label } = itemMark(item);
  const row = (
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
      onClick={pick ? undefined : () => openItem?.(item.id, order)}
    >
      {item.stale && <RowValue title={`No change for ${item.stale} days`}>Stale</RowValue>}
      {item.unread && <UnreadDot label="New" />}
      {owner}
      <AgoTime at={item.closedAt ?? item.createdAt} />
    </HomeRow>
  );
  if (!pick) return <li>{row}</li>;
  return (
    <li>
      {/* biome-ignore lint/a11y/noLabelWithoutControl: the checkbox is the control */}
      <label className="-ml-1.5 flex items-center gap-3 rounded-md pl-1.5 hover:bg-accent has-disabled:opacity-60">
        <Checkbox
          aria-label={`#${item.number} ${item.title}`}
          disabled={pick.disabled}
          checked={pick.on}
          onCheckedChange={(on) => pick.set(on === true)}
        />
        <span className="min-w-0 flex-1">{row}</span>
      </label>
    </li>
  );
}

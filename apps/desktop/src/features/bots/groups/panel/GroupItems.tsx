import type { GroupItem } from '@mesa/core';
import { CappedList } from '@/components/lists/CappedList';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { ItemOrderContext } from '../../activity/openItem';
import { BotAvatar } from '../../avatar/BotAvatar';
import { saysNow } from '../../botActivity';
import { botLabel } from '../../botName';
import { ItemRow } from '../../panel/home/ItemRow';
import type { BotSession, Bots } from '../../useBots';

const CLOSED = 5;

/** The items the group's bots work on, each with the bot that has it, and the closed ones folded. */
export function GroupItems({ items, bots }: { items: readonly GroupItem[]; bots: Bots }) {
  const open = items.filter(({ group }) => group !== 'closed');
  const closed = items.filter(({ group }) => group === 'closed');
  const row = (item: GroupItem) => {
    const bot = bots.named(item.bot);
    const worker = bots.sessions.find(
      (each): each is BotSession => each.managed && each.id === item.worker,
    );
    return (
      <ItemRow
        key={item.id}
        item={item}
        doing={item.group === 'closed' ? undefined : saysNow(worker)}
        owner={
          bot && (
            <span title={botLabel(bot.name)} className="flex shrink-0">
              <BotAvatar avatar={bot.avatar} size={16} />
              <span className="sr-only">{botLabel(bot.name)}</span>
            </span>
          )
        }
      />
    );
  };
  return (
    <ItemOrderContext value={[...open, ...closed].map(({ id }) => id)}>
      {open.length > 0 && (
        <FoldGroup name="Work items" count={open.length}>
          <ul>{open.map(row)}</ul>
        </FoldGroup>
      )}
      {closed.length > 0 && (
        <FoldGroup name="Closed" count={closed.length} folded={open.length > 0}>
          <CappedList items={closed} cap={CLOSED} noun="closed items" render={row} />
        </FoldGroup>
      )}
    </ItemOrderContext>
  );
}

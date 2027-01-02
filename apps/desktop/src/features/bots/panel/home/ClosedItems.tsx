import type { BotItems } from '@mesa/core';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { ItemOrderContext, useItemOrder } from '../../activity/openItem';
import { NEWEST } from './homeItems';
import { ItemRow } from './ItemRow';

/** The newest closed items, and the older ones once asked for. */
export function ClosedItems({ items }: { items: BotItems }) {
  const [all, setAll] = useState(false);
  const more = items.closedCount - NEWEST;
  if (all) return <AllClosed items={items} />;
  return (
    <>
      <ul>
        {items.closed.slice(0, NEWEST).map((item) => (
          <ItemRow key={item.id} item={item} />
        ))}
      </ul>
      {more > 0 && (
        <Button
          size="xs"
          variant="ghost"
          className="ml-4.5 text-muted-foreground"
          onClick={() => setAll(true)}
        >
          Show {more} more
        </Button>
      )}
    </>
  );
}

function AllClosed({ items }: { items: BotItems }) {
  const { data, refresh } = useCommand('bots.items', { name: items.bot, all: true });
  useSessionEvents(() => void refresh());
  const { closed } = data ?? items;
  // The newest are in Home's order already.
  const order = [...new Set([...useItemOrder(), ...closed.map(({ id }) => id)])];
  return (
    <ItemOrderContext value={order}>
      <ul>
        {closed.map((item) => (
          <ItemRow key={item.id} item={item} />
        ))}
      </ul>
    </ItemOrderContext>
  );
}

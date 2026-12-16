import type { BotItems } from '@mesa/core';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/useCommand';
import { useSessionEvents } from '@/lib/useSessionEvents';
import { ItemRow } from './ItemRow';

/** The newest closed items, and the older ones once asked for. */
export function ClosedItems({ items }: { items: BotItems }) {
  const [all, setAll] = useState(false);
  return (
    <>
      {all ? (
        <AllClosed items={items} />
      ) : (
        <ul>
          {items.closed.map((item) => (
            <ItemRow key={item.id} item={item} />
          ))}
        </ul>
      )}
      {!all && items.closedCount > items.closed.length && (
        <Button size="xs" variant="ghost" onClick={() => setAll(true)}>
          Show more
        </Button>
      )}
    </>
  );
}

function AllClosed({ items }: { items: BotItems }) {
  const { data, refresh } = useCommand('bots.items', { name: items.bot, all: true });
  useSessionEvents(() => void refresh());
  return (
    <ul>
      {(data ?? items).closed.map((item) => (
        <ItemRow key={item.id} item={item} />
      ))}
    </ul>
  );
}

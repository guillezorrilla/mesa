import type { TicketStatus } from '@/lib/client/sources/tickets';
import { clickupHex } from './clickup/ClickupStatus';
import { StatusIcon } from './StatusIcon';

/** A status in a list, a column's head or a menu: its icon, in its own color, and its name. */
export function StatusLabel({ name, category, color }: TicketStatus) {
  return (
    <>
      <StatusIcon category={category} color={clickupHex(color)} />
      <span className="truncate first-letter:uppercase">{name}</span>
    </>
  );
}

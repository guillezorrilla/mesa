import { useDraggable } from '@dnd-kit/core';
import type { ListedTicket } from '@mesa/core';
import { Assignees } from '@/features/tickets/list/Assignees';
import { rowId } from '@/features/tickets/list/GroupedTickets';
import { cn } from '@/lib/utils';
import { PriorityBadge } from './PriorityBadge';
import { SessionChip } from './SessionChip';
import { TicketKey } from './TicketKey';

/** A ticket on the board: its key, title, priority, session and assignee; raised while dragged. */
export function BoardCard(props: {
  ticket: ListedTicket;
  draggable: boolean;
  selected: boolean;
  onOpen: () => void;
}) {
  const { ticket } = props;
  const id = rowId(ticket);
  const { setNodeRef, listeners, transform, isDragging } = useDraggable({
    id,
    disabled: !props.draggable,
  });
  return (
    <button
      ref={setNodeRef}
      type="button"
      data-ticket={id}
      data-testid="board-card"
      aria-current={props.selected || undefined}
      // Only the pointer drags; from the keyboard the open ticket's Status menu moves it.
      {...listeners}
      onClick={props.onOpen}
      className={cn(
        'grid gap-2 rounded-md border bg-card p-3 text-left outline-none hover:border-foreground/20 focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-current:border-ring',
        isDragging && 'relative z-20 cursor-grabbing opacity-95 shadow-lg',
      )}
      style={
        transform ? { transform: `translate3d(${transform.x}px, ${transform.y}px, 0)` } : undefined
      }
    >
      <span className="flex items-center justify-between gap-2">
        <TicketKey ticket={ticket} />
        <Assignees ticket={ticket} />
      </span>
      <span className="line-clamp-2 font-medium text-[13px] leading-snug">{ticket.summary}</span>
      {(ticket.priority || ticket.sessions.length > 0) && (
        <span className="flex min-w-0 flex-wrap items-center gap-2">
          <PriorityBadge priority={ticket.priority} />
          <SessionChip sessions={ticket.sessions} />
        </span>
      )}
    </button>
  );
}

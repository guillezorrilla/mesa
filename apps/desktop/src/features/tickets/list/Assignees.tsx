import type { ListedTicket } from '@mesa/core';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { cn } from '@/lib/utils';

/** The names of who a listed ticket is assigned to; none when it is no one's. */
export const assigneesOf = (ticket: Pick<ListedTicket, 'assignee' | 'assignees'>) =>
  ticket.assignees?.map((a) => a.name) ?? (ticket.assignee ? [ticket.assignee] : []);

/** A row's assignees: up to two avatars, overlapping, or the unassigned one. */
export function Assignees({ ticket }: { ticket: Pick<ListedTicket, 'assignee' | 'assignees'> }) {
  const names = assigneesOf(ticket);
  if (names.length < 2) return <PersonAvatar name={names[0]} />;
  return (
    <span className="inline-flex">
      {names.slice(0, 2).map((name, at) => (
        <PersonAvatar key={name} name={name} className={cn(at > 0 && '-ml-1 ring-2 ring-card')} />
      ))}
    </span>
  );
}

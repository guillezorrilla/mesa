import { Button } from '@/components/ui/button';
import { SessionLine } from '../list/SessionLine';
import type { TicketSession } from './ticketFields';

/** The sessions on a ticket, each with its project and state, and a button that opens it. */
export function TicketSessions(props: {
  sessions: readonly TicketSession[];
  onSession: (id: string) => void;
}) {
  if (!props.sessions.length) return null;
  return (
    <ul aria-label="Sessions on this ticket" className="grid gap-1.5">
      {props.sessions.map((session) => (
        <li
          key={session.id}
          data-testid="ticket-session"
          className="flex items-center gap-2 rounded-md bg-muted/60 py-1 pr-1 pl-3 text-xs"
        >
          <SessionLine session={session} />
          <Button
            variant="ghost"
            size="xs"
            className="ml-auto"
            onClick={() => props.onSession(session.id)}
          >
            {session.bot ? 'Open chat' : 'Open session'}
          </Button>
        </li>
      ))}
    </ul>
  );
}

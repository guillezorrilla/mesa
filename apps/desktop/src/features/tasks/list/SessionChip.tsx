import { WAITING_STATES } from '@mesa/core/browser';
import { SessionState } from '@/features/tickets/list/SessionState';
import type { TicketSession } from '@/features/tickets/panel/ticketFields';

/** The session on a row's ticket, the one that waits on the person first, and how many others. */
export function SessionChip({ sessions }: { sessions: readonly TicketSession[] }) {
  const session = sessions.find(({ state }) => state && WAITING_STATES.has(state)) ?? sessions[0];
  if (!session) return null;
  return (
    <span className="flex min-w-0 items-center gap-1.5 text-[11px] text-muted-foreground">
      <span
        data-testid="session-chip"
        className="inline-flex h-5 min-w-0 items-center gap-1.5 rounded-sm bg-foreground/7 px-1.5 text-foreground"
      >
        <SessionState session={session} />
      </span>
      {sessions.length > 1 && `+${sessions.length - 1}`}
    </span>
  );
}

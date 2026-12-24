import { WAITING_STATES } from '@mesa/core/browser';
import { stateTone } from '@/features/sessions/state/stateTone';
import { cn } from '@/lib/utils';
import type { TicketSession } from '../panel/ticketFields';

/** A session on a ticket: a dot in its state's color, its project, and the state in words. */
export function SessionState(props: { session: TicketSession }) {
  const { project, state } = props.session;
  const tone = state ? stateTone(state) : undefined;
  return (
    <>
      <span
        aria-hidden
        className={cn('size-1.5 shrink-0 rounded-full', tone?.fill ?? 'bg-muted-foreground/40')}
      />
      <span className="truncate font-medium">{project}</span>
      {state && (
        <span className={cn('shrink-0', tone?.line)}>
          {WAITING_STATES.has(state) ? 'needs you' : tone?.label.toLowerCase()}
        </span>
      )}
    </>
  );
}

import { CornerDownRight } from 'lucide-react';
import { TRACKERS } from '../tracker/trackers';
import type { PanelTicket } from './ticketFields';
import type { useTicketDetail } from './useTicketDetail';

/** The task a ticket is a subtask of; nothing when it is none. */
export function ParentLine(props: {
  ticket: PanelTicket;
  full: ReturnType<typeof useTicketDetail>['full'];
}) {
  const { full } = props;
  if (!full || !('parent' in full) || !full.parent) return null;
  return (
    <div className="flex items-center gap-1.5 text-xs text-muted-foreground">
      <CornerDownRight aria-hidden className="size-3" />
      Subtask of{' '}
      <span className="font-mono">{TRACKERS[props.ticket.provider].shortKey(full.parent.key)}</span>
      {full.parent.summary}
    </div>
  );
}

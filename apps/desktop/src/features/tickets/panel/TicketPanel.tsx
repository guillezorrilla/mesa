import type { Ticket, TicketDefaults } from '@mesa/core';
import { ArrowLeft, ExternalLink } from 'lucide-react';
import { Button } from '@/components/ui/button';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { TicketStartPanel } from '../start/TicketStartPanel';
import { TrackerIcon } from '../tracker/TrackerIcon';
import { TRACKERS } from '../tracker/trackers';
import { TicketDetails } from './TicketDetails';
import { useTicketDetail } from './useTicketDetail';

/**
 * One ticket beside the Tickets tab's list: its key (with its tracker's icon, but on Jira) and link
 * to its tracker, the ticket (TicketDetails), and the Ticket starts (TicketStartPanel).
 */
export function TicketPanel(props: {
  project: string;
  ticket: Ticket;
  /** The sprints of the views listing it. */
  sprints: string[];
  defaults: TicketDefaults;
  prompt: string | null;
  onBack: () => void;
  /** It or its project's settings changed; a move says the status it moved `to`. */
  onChanged: (to?: TicketStatus) => void;
  onSession: (id: string) => void;
}) {
  const { ticket } = props;
  const tracker = TRACKERS[ticket.provider];
  const read = useTicketDetail(ticket, props.onChanged);
  const nouns = `${tracker.nouns[0]?.toUpperCase()}${tracker.nouns.slice(1)}`;
  return (
    <div className="flex min-h-0 flex-1 flex-col" data-testid="ticket-panel">
      <div className="grid flex-1 content-start gap-5 overflow-auto px-6 py-5">
        <div className="flex items-center gap-3 text-sm text-muted-foreground">
          <Button variant="ghost" size="sm" className="-ml-2 md:hidden" onClick={props.onBack}>
            <ArrowLeft aria-hidden /> {nouns}
          </Button>
          {tracker.mark && <TrackerIcon tracker={ticket.provider} className="size-3.5" />}
          <span className="font-mono">{tracker.shortKey(ticket.key)}</span>
          <a
            href={ticket.url}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-1 hover:text-foreground"
          >
            Open in {tracker.short} <ExternalLink aria-hidden className="size-3.5" />
          </a>
        </div>
        <TicketDetails
          ticket={ticket}
          read={read}
          sprints={props.sprints}
          onSession={props.onSession}
        />
      </div>
      <TicketStartPanel
        key={ticket.key}
        project={props.project}
        ticket={read.start}
        defaults={props.defaults}
        prompt={props.prompt}
        onChanged={props.onChanged}
        onSession={props.onSession}
      />
    </div>
  );
}

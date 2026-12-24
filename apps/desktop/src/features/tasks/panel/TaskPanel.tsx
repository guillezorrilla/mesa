import type { ListedTicket, ProjectRow } from '@mesa/core';
import { ExternalLink, X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { TicketDetails } from '@/features/tickets/panel/TicketDetails';
import { useTicketDetail } from '@/features/tickets/panel/useTicketDetail';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { TRACKERS } from '@/features/tickets/tracker/trackers';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { useKeptWidth } from '@/lib/window/useKeptWidth';
import { StartFromTicket } from './StartFromTicket';

/** The width bounds, and what the list keeps beside the panel, in pixels. */
const PANEL_WIDTH = { min: 400, max: 1600, initial: 640, step: 32 };
const LIST_MIN = 160;

/** One ticket over the right half of Tasks until its edge is dragged: where it is, the ticket whole, and Start session. */
export function TaskPanel(props: {
  ticket: ListedTicket;
  /** How wide Tasks is, 0 until measured. */
  room: number;
  projects: readonly ProjectRow[];
  /** It was assigned, started or moved, to `to`. */
  onChanged: (to?: TicketStatus) => void;
  onSession: (id: string) => void;
  onClose: () => void;
}) {
  const { ticket } = props;
  const { scope, sprint, epic } = ticket;
  const bounds = props.room ? { ...PANEL_WIDTH, initial: Math.round(props.room / 2) } : PANEL_WIDTH;
  const [width, setWidth] = useKeptWidth('mesa.tasks.panel.width', bounds);
  const tracker = TRACKERS[ticket.provider];
  const read = useTicketDetail(ticket, props.onChanged);
  const place = [`in ${scope.name}`, sprint?.name, epic?.name].filter(Boolean).join(', ');
  return (
    <aside
      aria-label="Ticket"
      data-testid="task-panel"
      className="absolute inset-y-0 right-0 z-20 flex flex-col border-l bg-background shadow-2xl"
      style={{ width, maxWidth: `calc(100% - ${LIST_MIN}px)` }}
    >
      <ResizeHandle
        label="Resize ticket"
        edge="left"
        width={width}
        bounds={bounds}
        keep={LIST_MIN}
        onWidth={setWidth}
      />
      <div className="flex h-11 shrink-0 items-center gap-2 border-b pr-3 pl-5 text-xs">
        <TrackerIcon tracker={ticket.provider} className="size-3.5 shrink-0" />
        <span className="shrink-0 font-mono">{tracker.shortKey(ticket.key)}</span>
        <span className="truncate text-muted-foreground" title={place}>
          {place}
        </span>
        <a
          href={ticket.url}
          target="_blank"
          rel="noopener noreferrer"
          className="ml-auto inline-flex shrink-0 items-center gap-1 rounded-md px-2 py-1 text-muted-foreground outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50"
        >
          Open in {tracker.short} <ExternalLink aria-hidden className="size-3.5" />
        </a>
        <IconButton label="Close" icon={X} onClick={props.onClose} />
      </div>
      <div className="grid flex-1 content-start gap-5 overflow-auto px-6 py-5">
        <TicketDetails
          ticket={ticket}
          read={read}
          sprints={sprint ? [sprint.name] : []}
          onSession={props.onSession}
          action={
            <StartFromTicket
              ticket={read.start}
              projects={props.projects}
              onChanged={() => {
                void read.refresh();
                props.onChanged();
              }}
              onSession={props.onSession}
            />
          }
        />
      </div>
    </aside>
  );
}

import type { ListedTicket, ProjectRow } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { ExternalLink, X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { TicketFieldsMenu } from '@/features/tickets/jira/TicketFieldsMenu';
import { rowId, ticketRow } from '@/features/tickets/list/GroupedTickets';
import { CommentBox } from '@/features/tickets/panel/CommentBox';
import { ParentLine } from '@/features/tickets/panel/ParentLine';
import { StatusMenu } from '@/features/tickets/panel/StatusMenu';
import { TicketAssignees } from '@/features/tickets/panel/TicketAssignees';
import { TicketPosts } from '@/features/tickets/panel/TicketPosts';
import { TicketSessions } from '@/features/tickets/panel/TicketSessions';
import { useTicketDetail } from '@/features/tickets/panel/useTicketDetail';
import { StatusLabel } from '@/features/tickets/StatusLabel';
import { StartChooser } from '@/features/tickets/start/StartChooser';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { fieldsOf, TRACKERS } from '@/features/tickets/tracker/trackers';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { useKeptWidth } from '@/lib/window/useKeptWidth';
import { PriorityBadge } from '../list/PriorityBadge';

/** The width bounds, and what stays in view beside the panel, in pixels. */
const PANEL_WIDTH = { min: 400, max: 1600, initial: 640, step: 32 };
const LIST_MIN = 160;

/**
 * One ticket in a sheet over the dimmed window, half as wide as Tasks until its edge is dragged: a
 * head that stays, with its status, whose it is and Start session, over its description, fields
 * and comments.
 */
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
  const { full } = read;
  const [choosing, setChoosing] = useState(false);
  const Fields = fieldsOf(ticket.provider);
  const place = [`in ${scope.name}`, sprint?.name, epic?.name].filter(Boolean).join(', ');
  return (
    <Dialog open onOpenChange={(open) => !open && props.onClose()}>
      <DialogContent
        data-testid="task-panel"
        aria-describedby={undefined}
        showCloseButton={false}
        className="inset-y-2 right-2 left-auto flex max-w-none translate-x-0 translate-y-0 flex-col gap-0 rounded-xl p-0 shadow-2xl data-[state=open]:zoom-in-100 data-[state=open]:slide-in-from-right-8 sm:max-w-none"
        style={{ width, maxWidth: `calc(100% - ${LIST_MIN}px)` }}
        // Not its first control, the resize edge.
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          (event.currentTarget as HTMLElement).focus();
        }}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          ticketRow(rowId(ticket))?.focus();
        }}
      >
        <ResizeHandle
          label="Resize ticket"
          edge="left"
          width={width}
          bounds={bounds}
          keep={LIST_MIN}
          onWidth={setWidth}
        />
        <header className="grid shrink-0 gap-3 border-b px-6 pt-3 pb-4">
          <div className="-mr-2 flex h-8 items-center gap-2 text-xs">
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
          <ParentLine ticket={ticket} full={full} />
          <DialogTitle asChild>
            <h2 className="break-words font-semibold text-xl leading-snug text-balance">
              {ticket.summary}
            </h2>
          </DialogTitle>
          <div className="-mt-1 flex flex-wrap items-center gap-x-2.5 gap-y-1 text-muted-foreground text-xs">
            {full && (full.reporter || full.created) && (
              <span>
                Opened {full.reporter && `by ${full.reporter}`}{' '}
                {full.created && timeAgo(full.created, Date.now())}
              </span>
            )}
            <PriorityBadge priority={ticket.priority} />
          </div>
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-[13px]">
            <StatusMenu
              ticket={ticket}
              onPick={read.move}
              className="h-8 max-w-full rounded-full border bg-foreground/4 pr-2.5 pl-2.5 font-medium"
            >
              <StatusLabel name={ticket.status} category={ticket.category} color={ticket.color} />
            </StatusMenu>
            <TicketAssignees read={read} />
            <div className="ml-auto">
              <Button onClick={() => setChoosing(true)}>Start session</Button>
            </div>
          </div>
        </header>
        <div className="@container grid flex-1 content-start gap-5 overflow-auto px-6 py-5">
          <TicketSessions sessions={read.sessions} onSession={props.onSession} />
          <TicketPosts
            read={read}
            fields={
              <div className="grid gap-1.5">
                <dl className="grid grid-cols-[5.5rem_minmax(0,1fr)] items-center gap-x-3 gap-y-2.5 text-[13px] @xl:grid-cols-[5.5rem_minmax(0,1fr)_5.5rem_minmax(0,1fr)]">
                  <Fields ticket={ticket} detail={full} sprints={sprint ? [sprint.name] : []} />
                </dl>
                {full?.fields && (
                  <TicketFieldsMenu
                    shown={full.fields}
                    disabled={read.acting}
                    onChange={read.setFields}
                  />
                )}
              </div>
            }
          />
          {full && (
            <CommentBox
              on={tracker.shortKey(ticket.key)}
              draft={rowId(ticket)}
              busy={read.acting}
              onComment={read.comment}
            />
          )}
        </div>
        {choosing && (
          <StartChooser
            projects={props.projects}
            ticket={{ ...ticket, mine: read.mine, scope: scope.id }}
            onTried={() => {
              void read.refresh();
              props.onChanged();
            }}
            onStarted={props.onSession}
            onClose={() => setChoosing(false)}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}

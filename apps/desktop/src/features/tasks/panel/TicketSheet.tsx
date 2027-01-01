import type { ListedTicket, ProjectRow } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { ExternalLink as ExternalLinkIcon, X } from 'lucide-react';
import { useState } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { IconButton } from '@/components/controls/IconButton';
import { SplitButton } from '@/components/controls/SplitButton';
import { TabLine } from '@/components/controls/TabLine';
import { Button } from '@/components/ui/button';
import { DialogTitle } from '@/components/ui/dialog';
import { useSendToBot } from '@/features/bots/send/useSendToBot';
import { ParentLine } from '@/features/tickets/panel/ParentLine';
import { StatusMenu } from '@/features/tickets/panel/StatusMenu';
import { TicketAssignees } from '@/features/tickets/panel/TicketAssignees';
import { useTicketDetail } from '@/features/tickets/panel/useTicketDetail';
import { StartChooser } from '@/features/tickets/start/StartChooser';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { TRACKERS } from '@/features/tickets/tracker/trackers';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { useNow } from '@/lib/time/useNow';
import { PriorityBadge } from '../list/PriorityBadge';
import { ActivityTab } from './ActivityTab';
import { ConversationTab } from './ConversationTab';

const TABS = [
  ['conversation', 'Conversation'],
  ['activity', 'Activity'],
] as const;

/**
 * What the sheet of one ticket holds: a head that stays, with its status, whose it is and Start
 * session, over its conversation or its activity.
 */
export function TicketSheet(props: {
  ticket: ListedTicket;
  projects: readonly ProjectRow[];
  /** It was assigned, started or moved, to `to`. */
  onChanged: (to?: TicketStatus) => void;
  onSession: (id: string) => void;
  onClose: () => void;
}) {
  const now = useNow();
  const { ticket } = props;
  const { scope, sprint, epic } = ticket;
  const [tab, setTab] = useState<(typeof TABS)[number][0]>('conversation');
  const tracker = TRACKERS[ticket.provider];
  const read = useTicketDetail(ticket, props.onChanged);
  const { full } = read;
  const [choosing, setChoosing] = useState(false);
  const send = useSendToBot(
    { task: ticket.id, site: ticket.site, called: tracker.shortKey(ticket.key) },
    () => {
      void read.refresh();
      props.onChanged();
    },
  );
  const place = [`in ${scope.name}`, sprint?.name, epic?.name].filter(Boolean).join(', ');
  return (
    <>
      <header className="grid shrink-0 gap-3 border-b px-6 pt-3">
        <div className="-mr-2 flex h-8 items-center gap-2 text-xs">
          <TrackerIcon tracker={ticket.provider} className="size-3.5 shrink-0" />
          <span className="shrink-0 font-mono">{tracker.shortKey(ticket.key)}</span>
          <span className="truncate text-muted-foreground" title={place}>
            {place}
          </span>
          <ExternalLink
            href={ticket.url}
            className="ml-auto inline-flex shrink-0 items-center gap-1 rounded-md px-2 py-1 text-muted-foreground outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/80"
          >
            Open in {tracker.short} <ExternalLinkIcon aria-hidden className="size-3.5" />
          </ExternalLink>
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
              {full.created && timeAgo(full.created, now)}
            </span>
          )}
          <PriorityBadge priority={ticket.priority} />
        </div>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-[13px]">
          <StatusMenu ticket={ticket} onPick={read.move} />
          <TicketAssignees read={read} />
          <div className="ml-auto">
            {send ? (
              <SplitButton
                size="default"
                menuLabel="More ways to start"
                menu={send.item}
                onClick={() => setChoosing(true)}
              >
                Start session
              </SplitButton>
            ) : (
              <Button onClick={() => setChoosing(true)}>Start session</Button>
            )}
          </div>
        </div>
        <TabLine label="Ticket" tabs={TABS} value={tab} onChange={setTab} />
      </header>
      <div
        role="tabpanel"
        aria-label={tab === 'activity' ? 'Activity' : 'Conversation'}
        className="@container grid flex-1 content-start gap-5 overflow-auto px-6 py-5"
      >
        {tab === 'conversation' ? (
          <ConversationTab ticket={ticket} read={read} onSession={props.onSession} />
        ) : (
          // What was done to it here is read again as its newest change.
          <ActivityTab key={`${ticket.status} ${read.assignees}`} ticket={ticket} />
        )}
      </div>
      {send?.dialog}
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
    </>
  );
}

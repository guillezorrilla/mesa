import type { ListedTicket } from '@mesa/core';
import { TicketFieldsMenu } from '@/features/tickets/jira/TicketFieldsMenu';
import { rowId } from '@/features/tickets/list/GroupedTickets';
import { CommentBox } from '@/features/tickets/panel/CommentBox';
import { TicketPosts } from '@/features/tickets/panel/TicketPosts';
import { TicketSessions } from '@/features/tickets/panel/TicketSessions';
import type { useTicketDetail } from '@/features/tickets/panel/useTicketDetail';
import { fieldsOf, TRACKERS } from '@/features/tickets/tracker/trackers';

/** The sessions on a ticket, its description and fields, its comments, and a box to add one. */
export function ConversationTab({
  ticket,
  read,
  onSession,
}: {
  ticket: ListedTicket;
  read: ReturnType<typeof useTicketDetail>;
  onSession: (id: string) => void;
}) {
  const { sprint } = ticket;
  const { full } = read;
  const Fields = fieldsOf(ticket.provider);
  return (
    <>
      <TicketSessions sessions={read.sessions} onSession={onSession} />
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
          on={TRACKERS[ticket.provider].shortKey(ticket.key)}
          draft={rowId(ticket)}
          busy={read.acting}
          onComment={read.comment}
        />
      )}
    </>
  );
}

import { TicketFieldsMenu } from '../jira/TicketFieldsMenu';
import { fieldsOf, TRACKERS } from '../tracker/trackers';
import { FieldRow } from './FieldRow';
import { ParentLine } from './ParentLine';
import { StatusMenu } from './StatusMenu';
import { TicketAssignees } from './TicketAssignees';
import { TicketPosts } from './TicketPosts';
import { TicketSessions } from './TicketSessions';
import type { PanelTicket } from './ticketFields';
import type { useTicketDetail } from './useTicketDetail';

/**
 * One ticket in the Tickets tab: the task it is a subtask of, its title, the sessions on it, Status
 * (GitHub's State), Assignee (or Assignees) and its tracker's own fields (TRACKERS), then what is
 * written on it.
 */
export function TicketDetails(props: {
  ticket: PanelTicket;
  read: ReturnType<typeof useTicketDetail>;
  /** The sprints it is listed in. */
  sprints: string[];
  onSession: (id: string) => void;
}) {
  const { ticket, read } = props;
  const { full } = read;
  const tracker = TRACKERS[ticket.provider];
  const Fields = fieldsOf(ticket.provider);
  return (
    <>
      <div className="grid gap-2">
        <ParentLine ticket={ticket} full={full} />
        <h2 className="text-xl leading-snug font-semibold text-balance">{ticket.summary}</h2>
      </div>
      <TicketSessions sessions={read.sessions} onSession={props.onSession} />
      <dl className="grid grid-cols-[6rem_minmax(0,1fr)] items-center gap-x-3 gap-y-2 text-sm">
        <FieldRow name={tracker.statusName} className="flex items-center gap-2">
          <StatusMenu ticket={ticket} onPick={read.move} className="-ml-1.5 rounded-md px-1.5 py-1">
            <tracker.Status ticket={ticket} />
          </StatusMenu>
        </FieldRow>
        <FieldRow
          name={tracker.several ? 'Assignees' : 'Assignee'}
          className="flex flex-wrap items-center gap-2"
        >
          <TicketAssignees read={read} />
        </FieldRow>
        <Fields ticket={ticket} detail={full} sprints={props.sprints} />
      </dl>
      {full?.fields && (
        <TicketFieldsMenu shown={full.fields} disabled={read.acting} onChange={read.setFields} />
      )}
      <TicketPosts read={read} />
    </>
  );
}

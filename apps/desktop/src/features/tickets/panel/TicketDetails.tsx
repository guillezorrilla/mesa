import { timeAgo } from '@mesa/core/browser';
import { CornerDownRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { TicketFieldsMenu } from '../jira/TicketFieldsMenu';
import { SessionLine } from '../list/SessionLine';
import { fieldsOf, TRACKERS } from '../tracker/trackers';
import { FieldRow } from './FieldRow';
import { StatusMenu } from './StatusMenu';
import type { PanelTicket } from './ticketFields';
import type { useTicketDetail } from './useTicketDetail';

/** Links in a ticket's text open in the browser, never in the app. */
const link = (href: string, children: ReactNode) => (
  <a className="text-primary underline" href={href} target="_blank" rel="noopener noreferrer">
    {children}
  </a>
);

/**
 * One ticket: the task it is a subtask of, its title with `action` beside it, the sessions on it,
 * Status (GitHub's State), Assignee (or Assignees) and its tracker's own fields (TRACKERS), then
 * its description and comments.
 */
export function TicketDetails(props: {
  ticket: PanelTicket;
  read: ReturnType<typeof useTicketDetail>;
  /** The sprints it is listed in. */
  sprints: string[];
  action?: ReactNode;
  onSession: (id: string) => void;
}) {
  const { ticket, read } = props;
  const { full, mine, assignees, sessions, acting, assign, setFields } = read;
  const tracker = TRACKERS[ticket.provider];
  const Fields = fieldsOf(ticket.provider);
  return (
    <>
      {full && 'parent' in full && full.parent && (
        <div className="-mb-3 flex items-center gap-1.5 text-xs text-muted-foreground">
          <CornerDownRight aria-hidden className="size-3" />
          Subtask of <span className="font-mono">{tracker.shortKey(full.parent.key)}</span>
          {full.parent.summary}
        </div>
      )}
      <div className="flex items-start gap-4">
        <h2 className="flex-1 text-xl leading-snug font-semibold text-balance">{ticket.summary}</h2>
        {props.action}
      </div>
      {sessions.length > 0 && (
        <ul aria-label="Sessions on this ticket" className="grid gap-1.5">
          {sessions.map((session) => (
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
                Open session
              </Button>
            </li>
          ))}
        </ul>
      )}
      <dl className="grid grid-cols-[6rem_minmax(0,1fr)] items-center gap-x-3 gap-y-2 text-sm">
        <FieldRow name={tracker.statusName} className="flex items-center gap-2">
          <StatusMenu ticket={read.now} disabled={acting} onPick={read.move}>
            <tracker.Status ticket={read.now} />
          </StatusMenu>
        </FieldRow>
        <FieldRow
          name={tracker.several ? 'Assignees' : 'Assignee'}
          className="flex flex-wrap items-center gap-2"
        >
          {assignees.length ? (
            assignees.map((name) => (
              <span key={name} className="inline-flex items-center gap-2">
                <PersonAvatar name={name} />
                {name}
              </span>
            ))
          ) : (
            <>
              <PersonAvatar />
              <span className="text-muted-foreground">Unassigned</span>
            </>
          )}
          {!mine && (
            <button
              type="button"
              className="text-primary hover:underline disabled:opacity-50"
              disabled={acting}
              onClick={assign}
            >
              Assign to me
            </button>
          )}
        </FieldRow>
        <Fields ticket={ticket} detail={full} sprints={props.sprints} />
      </dl>
      {full?.fields && (
        <TicketFieldsMenu shown={full.fields} disabled={acting} onChange={setFields} />
      )}
      <section aria-label="Description" className="grid gap-1.5">
        <h3 className="text-xs font-medium text-muted-foreground">Description</h3>
        {full ? (
          full.description ? (
            <div className="prose-sm max-w-[64ch] text-sm leading-relaxed [&_li]:ml-4 [&_li]:list-disc [&_p]:mb-2">
              <MarkdownView text={full.description} link={link} />
            </div>
          ) : (
            <Muted>No description.</Muted>
          )
        ) : (
          <Muted>{read.failed ?? 'Reading the ticket...'}</Muted>
        )}
      </section>
      {full && (
        <section aria-label="Comments" className="grid gap-3">
          <h3 className="text-xs font-medium text-muted-foreground">
            Comments {full.comments.length > 0 && <span>{full.comments.length}</span>}
          </h3>
          {full.comments.length ? (
            full.comments.map((comment, at) => (
              <div
                // biome-ignore lint/suspicious/noArrayIndexKey: comments never reorder; two can share an author and time.
                key={at}
                className="grid grid-cols-[auto_minmax(0,1fr)] gap-2.5 text-sm"
              >
                <PersonAvatar name={comment.author} />
                <div>
                  <span className="font-medium">{comment.author}</span>{' '}
                  <span className="text-xs text-muted-foreground">
                    {timeAgo(comment.created, Date.now())}
                  </span>
                  <div className="mt-0.5 [&_p]:mb-1.5">
                    <MarkdownView text={comment.markdown} link={link} />
                  </div>
                </div>
              </div>
            ))
          ) : (
            <Muted>No comments yet.</Muted>
          )}
        </section>
      )}
    </>
  );
}

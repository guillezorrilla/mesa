import type { Ticket, TicketDefaults } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { ArrowLeft, CornerDownRight, ExternalLink } from 'lucide-react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { TicketFieldsMenu } from '../jira/TicketFieldsMenu';
import { LiveDot } from '../LiveDot';
import { TicketStartPanel } from '../start/TicketStartPanel';
import { TrackerIcon } from '../tracker/TrackerIcon';
import { fieldsOf, TRACKERS } from '../tracker/trackers';
import { FieldRow } from './FieldRow';

/** Links in a ticket's text open in the browser, never in the app. */
const link = (href: string, children: React.ReactNode) => (
  <a className="text-primary underline" href={href} target="_blank" rel="noopener noreferrer">
    {children}
  </a>
);

/**
 * One ticket beside the list: its key (with its tracker's icon, but on Jira) and link to its
 * tracker, the task it is a subtask of, title, who has a session on it, Status (GitHub's State), Assignee (or Assignees) and
 * its tracker's own fields (TRACKERS), description and comments, and the Ticket starts
 * (TicketStartPanel).
 */
export function TicketPanel(props: {
  project: string;
  ticket: Ticket;
  /** The sprints of the views listing it. */
  sprints: string[];
  defaults: TicketDefaults;
  prompt: string | null;
  onBack: () => void;
  onChanged: () => void;
  onSession: (id: string) => void;
}) {
  const { ticket } = props;
  const tracker = TRACKERS[ticket.provider];
  const Fields = fieldsOf(ticket.provider);
  const detail = useCommand('tickets.show', { id: ticket.id });
  const run = useRun();
  const { acting, act } = useAct();
  const full = detail.data;
  const mine = full?.mine ?? ticket.mine;
  const listed = ticket.assignees?.map((a) => a.name) ?? (ticket.assignee ? [ticket.assignee] : []);
  const read =
    full && ('assignees' in full ? full.assignees : full.assignee ? [full.assignee] : []);
  const assignees = read?.map((a) => a.name) ?? listed;
  const sessions = full?.sessions ?? ticket.sessions;
  const nouns = `${tracker.nouns[0]?.toUpperCase()}${tracker.nouns.slice(1)}`;
  const assign = () =>
    void act(async () => {
      if (await run('tickets.assign', { id: ticket.id })) {
        await detail.refresh();
        props.onChanged();
      }
      return undefined;
    });
  const setFields = (ids: string[]) =>
    void act(async () => {
      if (await run('tickets.fieldsSet', { ids })) await detail.refresh();
      return undefined;
    });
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
        {full && 'parent' in full && full.parent && (
          <div className="-mb-3 flex items-center gap-1.5 text-xs text-muted-foreground">
            <CornerDownRight aria-hidden className="size-3" />
            Subtask of <span className="font-mono">{tracker.shortKey(full.parent.key)}</span>
            {full.parent.summary}
          </div>
        )}
        <h2 className="text-xl leading-snug font-semibold text-balance">{ticket.summary}</h2>
        {sessions.length > 0 && (
          <div className="flex items-center gap-2.5 rounded-lg bg-state-working/10 px-3 py-2 text-sm">
            <LiveDot />
            <span>
              A session is working on this in{' '}
              <b className="font-medium">{sessions.map((s) => s.project).join(', ')}</b>.
            </span>
          </div>
        )}
        <dl className="grid grid-cols-[6rem_minmax(0,1fr)] items-center gap-x-3 gap-y-2 text-sm">
          <FieldRow name={tracker.statusName} className="flex items-center gap-2">
            <tracker.Status ticket={ticket} />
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
            <Muted>Reading the ticket...</Muted>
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
      </div>
      <TicketStartPanel
        key={ticket.key}
        project={props.project}
        ticket={{
          key: ticket.key,
          id: ticket.id,
          label: tracker.shortKey(ticket.key),
          provider: ticket.provider,
          several: tracker.several,
          progresses: tracker.progress,
          trackerName: tracker.short,
          url: ticket.url,
          summary: ticket.summary,
          mine,
          assignee: assignees.join(', ') || undefined,
        }}
        defaults={props.defaults}
        prompt={props.prompt}
        onChanged={props.onChanged}
        onSession={props.onSession}
      />
    </div>
  );
}

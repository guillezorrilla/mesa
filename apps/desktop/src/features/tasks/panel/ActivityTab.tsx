import type { ListedTicket, TicketChange } from '@mesa/core';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { AgoTime } from '@/components/figures/AgoTime';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { ErrorLine } from '@/components/status/ErrorLine';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { useTicketActivity } from './useTicketActivity';

/** One change as a line: who, what, when. The tracker's words are shown as plain text. */
function ChangeLine({ change, ticket }: { change: TicketChange; ticket: ListedTicket }) {
  const { by, text, link, at } = change;
  return (
    <li data-testid="ticket-change" className="flex items-start gap-2.5 py-2 text-[13px]">
      {by ? (
        <PersonAvatar name={by} />
      ) : (
        <span className="grid size-5 shrink-0 place-items-center">
          <TrackerIcon tracker={ticket.provider} className="size-3.5" />
        </span>
      )}
      <p className="min-w-0 flex-1 break-words text-muted-foreground leading-5">
        {by && <span className="font-medium text-foreground">{by} </span>}
        {text}
        {link && (
          <>
            {' '}
            <ExternalLink
              href={link.url}
              className="rounded-sm text-foreground underline underline-offset-2 outline-none focus-visible:ring-[3px] focus-visible:ring-ring/80"
            >
              {link.title}
            </ExternalLink>
          </>
        )}
      </p>
      <span title={new Date(at).toLocaleString()} className="shrink-0 leading-5">
        <AgoTime at={at} />
      </span>
    </li>
  );
}

/** What changed on a ticket, newest first, read when the tab opens. */
export function ActivityTab({ ticket }: { ticket: ListedTicket }) {
  const read = useTicketActivity(ticket);
  const { changes, note } = read;
  if (!changes)
    return read.failed ? (
      <RetryAlert title="Its activity did not read" message={read.failed} onRetry={read.refresh} />
    ) : (
      <Muted role="status">Reading its activity...</Muted>
    );
  return (
    <div className="grid justify-items-start gap-3">
      {read.failed && (
        <RetryAlert
          title="Its newest changes did not read"
          message={read.failed}
          onRetry={read.refresh}
        />
      )}
      {changes.length > 0 ? (
        <ul className="w-full divide-y">
          {changes.map((change) => (
            <ChangeLine key={change.id} change={change} ticket={ticket} />
          ))}
        </ul>
      ) : (
        !note && !read.more && <Muted>No changes yet.</Muted>
      )}
      {note && <Muted>{note}</Muted>}
      <ErrorLine>{read.olderFailed}</ErrorLine>
      {read.more && (
        <Button variant="outline" size="sm" disabled={read.reading} onClick={read.loadOlder}>
          {read.reading ? 'Reading older changes...' : 'Load older changes'}
        </Button>
      )}
    </div>
  );
}

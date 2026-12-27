import type { TreeRow } from '@mesa/core';
import { crewTitle, doingNow, reportedState, shortAgo } from '@mesa/core/browser';
import { ChevronDown, ChevronRight, TriangleAlert, X } from 'lucide-react';
import { Spinner } from '@/components/status/Spinner';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { SessionAgentIcon } from '../../state/SessionAgentIcon';
import { StateIcon } from '../../state/StateIcon';
import { useUnreadContext } from '../../useUnread';
import type { NestedRow } from '../sidebarGroups';
import { SessionsMenu } from './SessionsMenu';

const SETUP_FAILED = 'Setup failed, click to open its Setup session';

/**
 * A session's children inside its sidebar card (CONTEXT.md, Crew), one button each: the state
 * it reported (reportedState) as an icon, its task's title (crewTitle), how long ago its state
 * changed, and what it is doing now (doingNow), filled and bold while unread, as a card is; a
 * click opens it. On hover an X archives it, and its right-click menu archives it or marks it
 * unread or read, never its card's session. A failed setup shows as a red
 * mark that opens its Setup session: the card's own above the rows, a row's beside its time while
 * the worker has not settled (done or failed).
 */
export function WorkerRows(props: {
  /** The card's session. */
  owner: string;
  rows: readonly NestedRow[];
  folded: boolean;
  onToggle: () => void;
  /** A session's failed Setup sessions. */
  failedSetupsOf: (id: string) => readonly TreeRow[];
  /** The shown session's id. */
  selected?: string;
  onOpen: (id: string) => void;
  onArchive?: (id: string) => void;
}) {
  const now = useNow();
  const { live } = usePlace();
  const unreadContext = useUnreadContext();
  /** A row's mark is the warning icon alone, so its title keeps the room; the card's says so. */
  const marks = (owner: string, worded = false) =>
    props.failedSetupsOf(owner).map((setup) => (
      <button
        key={setup.id}
        type="button"
        data-testid="setup-failed"
        aria-label={SETUP_FAILED}
        title={SETUP_FAILED}
        className="pointer-events-auto flex items-center gap-1 rounded px-0.5 font-mono text-[10px] text-state-failed hover:bg-state-failed/15 focus-visible:outline-2 focus-visible:outline-ring"
        onClick={() => props.onOpen(setup.id)}
      >
        <TriangleAlert aria-hidden className="size-3" />
        {worded && 'setup failed'}
      </button>
    ));
  const failures = marks(props.owner, true);
  const working = props.rows.filter(
    ({ session }) => session.alive && reportedState(session) === 'working',
  ).length;
  const Chevron = props.folded ? ChevronRight : ChevronDown;
  const workers = !props.folded && (
    <ul aria-label="Crew">
      {props.rows.map(({ session, depth }) => {
        const title = crewTitle(session);
        const doing = doingNow(session);
        const shown = reportedState(session);
        const unread = unreadContext?.unread(session) ?? false;
        // A worker that settled (done or failed) has no setup left to worry about.
        const setups = shown === 'done' || shown === 'failed' ? [] : marks(session.id);
        return (
          <li key={session.id} className="group/worker relative min-w-0">
            <SessionsMenu
              count={1}
              // Its card's menu stays shut: this one is the worker's own.
              onOpen={(event) => event.stopPropagation()}
              onArchive={() => props.onArchive?.(session.id)}
              unread={unread}
              onMark={
                session.managed && unreadContext
                  ? (to) => unreadContext.mark([session.id], to)
                  : undefined
              }
            >
              <button
                type="button"
                data-testid="sidebar-worker"
                data-session-id={session.id}
                aria-current={props.selected === session.id ? 'page' : undefined}
                data-unread={unread || undefined}
                title={`Open ${title}${unread ? ', unread' : ''}`}
                style={{ paddingLeft: `${0.25 + depth * 0.75}rem` }}
                className={cn(
                  'grid w-full min-w-0 grid-cols-[0.75rem_minmax(0,1fr)] items-center gap-x-2 rounded py-1 pr-1.5 text-left text-[11px] hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring',
                  props.selected === session.id && 'bg-ring/15',
                  // The unread fill wins over the selection's, as on a card.
                  unread && 'bg-state-unread/15 hover:bg-state-unread/20',
                )}
                onClick={() => props.onOpen(session.id)}
              >
                <StateIcon state={shown} />
                {/* Clears the time, and the setup mark, which sit over this line's end. */}
                <span
                  className={cn(
                    'flex min-w-0 items-center gap-1.5',
                    setups.length ? 'pr-15' : 'pr-10',
                  )}
                >
                  <SessionAgentIcon agent={session.agent} />
                  <span className={cn('truncate', unread && 'font-bold')}>{title}</span>
                </span>
                {doing && (
                  <span
                    data-testid="worker-doing"
                    className="col-start-2 truncate font-mono text-[10px] text-muted-foreground"
                  >
                    {doing}
                  </span>
                )}
              </button>
            </SessionsMenu>
            <span className="pointer-events-none absolute top-1 right-1.5 flex items-center gap-1.5">
              {setups}
              <span
                title={new Date(session.lastState.at).toLocaleString()}
                className="font-mono text-[10px] text-muted-foreground tabular-nums group-focus-within/worker:opacity-0 group-hover/worker:opacity-0"
              >
                {shortAgo(session.lastState.at, now)}
              </span>
              {/* Over the time, which hides while it shows. */}
              {session.managed && live && (
                <button
                  type="button"
                  aria-label={`Archive ${title} (${session.id})`}
                  className="absolute right-0 rounded p-0.5 text-muted-foreground opacity-0 hover:bg-accent hover:text-foreground group-focus-within/worker:pointer-events-auto group-focus-within/worker:opacity-100 group-hover/worker:pointer-events-auto group-hover/worker:opacity-100"
                  onClick={() => props.onArchive?.(session.id)}
                >
                  <X aria-hidden className="size-3" />
                </button>
              )}
            </span>
          </li>
        );
      })}
    </ul>
  );
  return (
    <div className="mx-1 border-t border-border/60">
      {failures.length > 0 && <div className="flex flex-col items-start pt-1 pl-3">{failures}</div>}
      {props.rows.length > 0 && (
        <Button
          type="button"
          variant="ghost"
          size="xs"
          data-testid="sidebar-crew"
          aria-expanded={!props.folded}
          className="w-full justify-start gap-1.5 text-muted-foreground tabular-nums"
          onClick={props.onToggle}
        >
          <Chevron aria-hidden />
          Crew <span className="font-normal">{props.rows.length}</span>
          {working > 0 && (
            <span className="ml-auto flex items-center gap-1 font-normal text-[11px] text-state-working">
              <Spinner className="size-3" />
              {working} working
            </span>
          )}
        </Button>
      )}
      {props.rows.length > 0 && workers}
    </div>
  );
}

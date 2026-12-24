import type { ListedTicket, ProjectRow, TreeRow } from '@mesa/core';
import { reportedState } from '@mesa/core/browser';
import { useCallback, useMemo, useRef, useState } from 'react';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { rowId, ticketRow } from '@/features/tickets/list/GroupedTickets';
import { inStatus } from '@/features/tickets/list/inStatus';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { useReadAt } from '@/lib/time/useReadAt';
import { useElementWidth } from '@/lib/window/useElementSize';
import { MoreTickets } from './list/MoreTickets';
import { TaskBoard } from './list/TaskBoard';
import { TaskList } from './list/TaskList';
import { neverConnected, TrackerNotices } from './list/TrackerNotices';
import { useAllTickets } from './list/useAllTickets';
import { TaskPanel } from './panel/TaskPanel';
import { useEscape } from './panel/useEscape';
import { useTasksFilter } from './scope/useTasksFilter';
import { TasksBar } from './TasksBar';
import { TasksHeader } from './TasksHeader';
import { SavedViews } from './views/SavedViews';

/**
 * Tasks (CONTEXT.md): the open tickets of every tracker, narrowed to a tracker, a scope in it and
 * what that holds, or a saved view, and grouped, in a list or on a board. A ticket opens over the right half, where a
 * session starts from it; Escape closes it.
 */
export function TasksScreen(props: {
  projects: readonly ProjectRow[];
  sessions: readonly TreeRow[];
  onSession: (id: string) => void;
}) {
  const screen = useRef<HTMLElement>(null);
  const room = useElementWidth(screen, 0);
  const filter = useTasksFilter();
  const { tracker, view } = filter;
  const scope = (filter.scope && filter.inside) ?? filter.scope;
  const [withSession, setWithSession] = useState(false);
  const [mine, setMine] = useState(false);
  const [query, setQuery] = useState('');
  const [opened, setOpened] = useState<ListedTicket>();
  const list = useAllTickets({
    ...(tracker ? { tracker } : {}),
    ...(scope ? { scope: scope.id } : {}),
    ...(view ? { view } : {}),
    ...(withSession ? { withSession } : {}),
    ...(mine && !view ? { mine } : {}),
  });
  const scopes = useCommand('tickets.scopes', tracker ? { tracker } : {});
  const sources = useCommand('sources.list');
  const views = useCommand('tickets.views');
  const run = useRun();
  const readAt = useReadAt(list.read);
  const projects = props.projects.filter((project) => !project.hidden);

  // The Session Board's states are newer than those the list was read with.
  const { sessions } = props;
  const states = useMemo(
    () => new Map(sessions.map((row) => [row.id, reportedState(row)])),
    [sessions],
  );
  const withStates = (ticket: ListedTicket): ListedTicket => ({
    ...ticket,
    sessions: ticket.sessions.map((each) => ({
      ...each,
      state: states.get(each.id) ?? each.state,
    })),
  });
  const all = list.tickets.map(withStates);
  const words = query.trim().toLowerCase();
  const tickets = all.filter((ticket) =>
    `${ticket.key} ${ticket.summary}`.toLowerCase().includes(words),
  );
  // One the list no longer has stays open as it was.
  const shown = opened && (all.find((ticket) => rowId(ticket) === rowId(opened)) ?? opened);

  const openedId = opened && rowId(opened);
  const close = useCallback(() => {
    setOpened(undefined);
    ticketRow(openedId)?.focus();
  }, [openedId]);
  useEscape(opened !== undefined, close);

  // The card shows where it was dropped at once, and goes back when its tracker refuses.
  const moving = useRef(new Set<string>());
  const move = async (ticket: ListedTicket, to: TicketStatus) => {
    const { id, site, status: name, category, color } = ticket;
    // One move of a ticket at a time, so the first's answer never undoes the second.
    if (moving.current.has(rowId(ticket))) return;
    moving.current.add(rowId(ticket));
    list.place(ticket, to);
    if (!(await run('tickets.move', { id, site, status: to.name })))
      list.place(ticket, { name, category, ...(color ? { color } : {}) });
    moving.current.delete(rowId(ticket));
  };

  const readAll = () => {
    list.refresh();
    void scopes.refreshEverywhere();
    void sources.refresh();
  };
  const trackers = list.trackers ?? [];
  const github = scopes.data?.trackers.find((entry) => entry.tracker === 'github');
  const noRepos = github !== undefined && !github.error && github.scopes.length === 0;
  const more = trackers.some((entry) => entry.more);
  const read = trackers.filter((entry) => !neverConnected(entry, sources.data?.sources));
  const empty = !read.length
    ? 'Connect a tracker to see its tickets here.'
    : read.every((entry) => entry.error)
      ? 'Its tickets did not read.'
      : words && all.length
        ? `No ticket matches${more ? ' among those read so far' : ''}.`
        : withSession
          ? 'No session is working on a ticket here.'
          : 'No open tickets here.';
  return (
    <section
      ref={screen}
      aria-label="Tasks"
      data-testid="tasks-screen"
      className="@container relative flex h-full flex-col overflow-hidden"
    >
      <TasksHeader
        filter={filter}
        projects={projects}
        readAt={readAt}
        busy={list.busy}
        onRefresh={readAll}
      />
      <TasksBar
        views={<SavedViews filter={filter} views={views} projects={projects} />}
        withSession={withSession}
        onWithSession={setWithSession}
        mine={mine}
        onMine={setMine}
        mineFixed={view !== undefined}
        grouping={filter.grouping}
        onGrouping={filter.group}
        layout={filter.layout}
        onLayout={filter.layAs}
        count={list.trackers ? `${tickets.length}${more ? '+' : ''}` : ''}
        query={query}
        onQuery={setQuery}
      />
      <TrackerNotices
        trackers={trackers}
        sources={sources.data?.sources}
        only={tracker}
        noRepos={noRepos}
        reading={list.reading}
        onRetry={(entry) => (entry.next ? list.loadMore(entry) : list.refresh())}
        onConnected={readAll}
      />
      <div className="min-h-0 flex-1 overflow-auto">
        {tickets.length > 0 && filter.layout === 'board' ? (
          <TaskBoard
            tickets={tickets}
            grouping={filter.grouping}
            opened={openedId}
            onOpen={setOpened}
            // The open ticket would cover the columns to drop on.
            onHold={() => setOpened(undefined)}
            onMove={(ticket, to) => void move(ticket, to)}
          />
        ) : tickets.length > 0 ? (
          <TaskList
            tickets={tickets}
            grouping={filter.grouping}
            opened={openedId}
            onOpen={setOpened}
          />
        ) : list.trackers ? (
          <Muted className="border-t px-5 py-10 text-center">{empty}</Muted>
        ) : list.error ? (
          <RetryAlert
            className="mx-5 w-auto"
            title="The tickets did not read"
            message={list.error.message}
            onRetry={list.refresh}
          />
        ) : (
          <Muted role="status" className="border-t px-5 py-10 text-center">
            Reading your trackers...
          </Muted>
        )}
        <MoreTickets trackers={trackers} reading={list.reading} onMore={list.loadMore} />
      </div>
      {shown && (
        <TaskPanel
          key={openedId}
          ticket={shown}
          room={room}
          projects={projects}
          onChanged={(to) => {
            if (!to) return list.reread();
            list.place(shown, to);
            // One the list no longer has shows its move too.
            setOpened((now) => now && inStatus([now], shown, to)[0]);
          }}
          onSession={props.onSession}
          onClose={close}
        />
      )}
    </section>
  );
}

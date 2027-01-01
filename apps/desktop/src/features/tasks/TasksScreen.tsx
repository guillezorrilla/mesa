import type { ListedTicket, ProjectRow, TreeRow } from '@mesa/core';
import { reportedState } from '@mesa/core/browser';
import { ListTodo, Plug, SearchX, Unplug } from 'lucide-react';
import { useRef, useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import { useReadAt } from '@/lib/time/useReadAt';
import { useElementWidth } from '@/lib/window/useElementSize';
import { TaskBoard } from './board/TaskBoard';
import { groupingsOf } from './list/groupTickets';
import { inStatus } from './list/inStatus';
import { MoreTickets } from './list/MoreTickets';
import { rowId } from './list/rowId';
import { TaskList } from './list/TaskList';
import { neverConnected, TrackerNotices } from './list/TrackerNotices';
import { useAllTickets } from './list/useAllTickets';
import { useMoveTicket } from './list/useMoveTicket';
import { TaskPanel } from './panel/TaskPanel';
import { useTasksFilter } from './scope/useTasksFilter';
import { TasksBar } from './TasksBar';
import { TasksHeader } from './TasksHeader';
import { SavedViews } from './views/SavedViews';

/**
 * Tasks (CONTEXT.md): the open tickets of every tracker, narrowed to a tracker, a scope in it and
 * what that holds, or a saved view, and grouped, in a list or on a board. A ticket opens in a sheet
 * over it, where a session starts from it.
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
  // Apart from the ticket, which stays while its sheet animates out.
  const [open, setOpen] = useState(false);
  const show = (ticket: ListedTicket) => {
    setOpened(ticket);
    setOpen(true);
  };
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
  const readAt = useReadAt(list.read);
  const projects = props.projects.filter((project) => !project.hidden);

  // The Session Board's states are newer than those the list was read with.
  const { sessions } = props;
  const states = new Map(sessions.map((row) => [row.id, reportedState(row)]));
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
  const selected = open ? openedId : undefined;

  const groupings = groupingsOf(tracker);
  // Another tracker may have been grouped by what this one does not have.
  const grouping = filter.grouping in groupings ? filter.grouping : 'status';
  const move = useMoveTicket(list.place);
  const readAll = () => {
    return Promise.all([list.refresh(), scopes.refreshEverywhere(), sources.refresh()]);
  };
  const trackers = list.trackers ?? [];
  const github = scopes.data?.trackers.find((entry) => entry.tracker === 'github');
  const noRepos = github !== undefined && !github.error && github.scopes.length === 0;
  const more = trackers.some((entry) => entry.more);
  const read = trackers.filter((entry) => !neverConnected(entry, sources.data?.sources));
  // A board whose tracker says its columns shows them with no ticket in them too.
  const narrowed = words || withSession || (mine && !view);
  const bare = list.columns && !narrowed && read.every((entry) => !entry.error);
  const undo = (label: string, onClick: () => void) => (
    <Button size="sm" variant="outline" onClick={onClick}>
      {label}
    </Button>
  );
  const empty = !read.length
    ? {
        icon: Plug,
        title: 'No tracker connected',
        message: 'Connect a tracker above to see its tickets here.',
      }
    : read.every((entry) => entry.error)
      ? { icon: Unplug, title: 'No tickets to show', message: 'Above is what each tracker needs.' }
      : words && all.length
        ? {
            icon: SearchX,
            title: `No ticket matches${more ? ' among those read so far' : ''}`,
            message: 'Try a title or a key.',
            action: undo('Clear the search', () => setQuery('')),
          }
        : withSession
          ? {
              icon: ListTodo,
              title: 'No session is working on a ticket here',
              message: 'Start one from a ticket, and the ticket shows here.',
              action: undo('Show every ticket', () => setWithSession(false)),
            }
          : {
              icon: ListTodo,
              title: 'No open tickets here',
              message: 'New ones show up here once their tracker has them.',
              ...(mine && !view ? { action: undo("Show everyone's", () => setMine(false)) } : {}),
            };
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
        grouping={grouping}
        groupings={groupings}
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
        {filter.layout === 'board' && (tickets.length > 0 || bare) ? (
          <TaskBoard
            // Each grouping folds its own.
            key={grouping}
            tickets={tickets}
            columns={list.columns}
            grouping={grouping}
            groupedBy={groupings[grouping]}
            opened={selected}
            onOpen={show}
            onMove={(ticket, to, own) => void move(ticket, to, own)}
          />
        ) : tickets.length > 0 ? (
          <TaskList
            tickets={tickets}
            grouping={grouping}
            groupedBy={groupings[grouping]}
            opened={selected}
            onOpen={show}
          />
        ) : list.trackers ? (
          <div className="grid h-4/5 border-t">
            <CenteredState {...empty} />
          </div>
        ) : list.error ? (
          <div className="grid h-4/5 border-t">
            <RetryState
              title="The tickets could not be read"
              message={list.error.message}
              onRetry={readAll}
            />
          </div>
        ) : (
          <div className="grid h-4/5 border-t">
            <WorkingState>Reading your trackers</WorkingState>
          </div>
        )}
        <MoreTickets trackers={trackers} reading={list.reading} onMore={list.loadMore} />
      </div>
      {shown && (
        <TaskPanel
          key={openedId}
          open={open}
          ticket={shown}
          room={room}
          projects={projects}
          onChanged={(to) => {
            if (!to) return list.reread();
            list.place(shown, to);
            // One the list no longer has shows its move too.
            setOpened((now) => now && inStatus([now], shown, to)[0]);
          }}
          onSession={(id) => {
            // The sheet would stay over the session.
            setOpen(false);
            props.onSession(id);
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </section>
  );
}

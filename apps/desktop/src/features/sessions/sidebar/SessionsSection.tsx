import type { TreeRow } from '@mesa/core';
import { GENERAL_PROJECT, moveSession } from '@mesa/core/browser';
import { RotateCcw } from 'lucide-react';
import { useRef } from 'react';
import { SortableCard, SortableCards } from '@/components/lists/SortableCards';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { projectUrgency } from '@/features/projects/sidebar/projectUrgency';
import { LiveActions } from '@/lib/place/LiveActions';
import { cn } from '@/lib/utils';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import type { SelectionInput } from '../selection/sessionSelection';
import { StartingSessions } from '../start/StartingSessions';
import type { SessionLocation } from '../start/useStartSession';
import { useUnreadContext } from '../useUnread';
import { ArchivedSection } from './ArchivedSection';
import { SessionCard } from './card/SessionCard';
import { SessionsMenu } from './card/SessionsMenu';
import { WorkerRows } from './card/WorkerRows';
import { ProjectSessionsGroup } from './ProjectSessionsGroup';
import type { SidebarGroups } from './sidebarGroups';

/**
 * The sidebar's sessions: active sessions by project, then General, Other, and Recoverable, as one
 * multi-selection that the right-click menu or a chosen card's More menu archives or marks unread
 * or read, and the Archived section at the bottom. A card holds its children's rows (WorkerRows),
 * which open them. A project's cards reorder within it, dragged or with Option+Arrow.
 */
export function SessionsSection(props: {
  groups: SidebarGroups;
  /** The sessions the groups were made from: each project's most pressing state is read from them. */
  sessions: readonly TreeRow[];
  /** The ids of the sessions on the board, which the Archived section watches. */
  onBoard: readonly string[];
  /** The cards' rendered order (sidebarOrder), which the arrow keys step through. */
  order: readonly string[];
  view: WorkspaceView;
  onView: (view: WorkspaceView) => void;
  /** Projects whose session cards are folded away. */
  closedProjects: readonly string[];
  onToggleProject: (name: string) => void;
  /** Sessions whose cards show only their title. */
  compactSessions: readonly string[];
  onToggleCompact: (id: string) => void;
  foldedCrew: ReadonlySet<string>;
  onToggleCrew: (id: string) => void;
  /** The selected sessions, in selection order. */
  chosen: readonly string[];
  onSelection: (input: SelectionInput) => void;
  /** A project's action changed the list. */
  onProjectsChanged: () => void;
  onProjectUnregistered: (name: string) => void;
  onArchiveSessions?: (ids: string[]) => void;
  /** Recoverable's Restore all: resumes every recoverable session. */
  onRestoreAll?: () => void;
  /** A restore runs: Recoverable says so in place of Restore all. */
  restoring?: boolean;
  starting?: readonly string[];
  onNewSession?: (project: string, kind: SessionLocation, parent?: string) => void;
  onArchiveSession?: (id: string) => void;
  onDependencySession?: (id: string) => void;
  /** Opens Share on a session, from its Shared mark. */
  onShareSession?: (id: string) => void;
  /** Saves a project's cards in a new order. */
  onReorder?: (project: string, ids: string[]) => void;
}) {
  const { groups, view, onView } = props;
  const { byActivity, active, stranded, general, other, inProject, crewOf, failedSetupsOf } =
    groups;
  const { chosen, onSelection, order } = props;
  const unread = useUnreadContext();
  const list = useRef<HTMLDivElement>(null);
  /** Focuses the card `by` places from `id`, Shift-clicking it with `shift`; none past either end. */
  const step = (id: string, by: number, shift: boolean) => {
    const next = order[order.indexOf(id) + by];
    if (!next) return;
    list.current?.querySelector<HTMLElement>(`[data-session-id="${next}"]`)?.focus();
    if (shift) onSelection({ kind: 'click', id: next, shift: true, from: id });
  };
  /** Opens a session from a row inside a card, as a plain click on its own card would. */
  const open = (id: string) => {
    onSelection({ kind: 'click', id, shift: false, toggle: false });
    onView({ kind: 'session', id });
  };
  /** A card, with its children's rows; with `onMove`, Option+Arrow moves it within its project. */
  const card = (session: TreeRow, onMove?: (by: 1 | -1) => void) => {
    const rows = crewOf(session.id);
    const count = chosen.includes(session.id) ? chosen.length : 1;
    const ids = count > 1 ? [...chosen] : [session.id];
    const archive = () => props.onArchiveSessions?.(ids);
    const mark = (to: boolean) => unread?.mark(ids, to);
    const shownUnread = unread?.unread(session) ?? false;
    return (
      <SessionsMenu
        key={session.id}
        count={count}
        onOpen={() => onSelection({ kind: 'context', id: session.id })}
        onArchive={archive}
        unread={shownUnread}
        onMark={session.managed && unread ? mark : undefined}
      >
        <SessionCard
          session={session}
          unread={shownUnread}
          selected={view.kind === 'session' && view.id === session.id}
          chosen={chosen.includes(session.id)}
          compact={props.compactSessions.includes(session.id)}
          onToggleCompact={() => props.onToggleCompact(session.id)}
          onSelect={(keys) => {
            onSelection({ kind: 'click', id: session.id, ...keys });
            if (!keys.shift && !keys.toggle) onView({ kind: 'session', id: session.id });
          }}
          onStep={(by, shift) => step(session.id, by, shift)}
          onMove={onMove}
          chosenCount={count}
          onArchiveChosen={archive}
          onMarkChosen={mark}
          onNewSession={props.onNewSession}
          onArchiveSession={props.onArchiveSession}
          onDependencySession={props.onDependencySession}
          onShareSession={props.onShareSession}
          crew={
            (rows.length > 0 || failedSetupsOf(session.id).length > 0) && (
              <WorkerRows
                owner={session.id}
                rows={rows}
                folded={props.foldedCrew.has(session.id)}
                onToggle={() => props.onToggleCrew(session.id)}
                failedSetupsOf={failedSetupsOf}
                selected={view.kind === 'session' ? view.id : undefined}
                onOpen={open}
                onArchive={props.onArchiveSession}
              />
            )
          }
        />
      </SessionsMenu>
    );
  };
  /**
   * A project's cards: two or more reorder among themselves, dragged (SortableCards) or with
   * Option+Arrow, and save the new order; one alone is a plain card.
   */
  const projectCards = (project: string, sessions: readonly TreeRow[]) => {
    if (sessions.length < 2) return sessions.map((session) => card(session));
    const ids = sessions.map((session) => session.id);
    const reorder = (next: string[]) => props.onReorder?.(project, next);
    const move = (id: string) => (by: 1 | -1) => {
      const at = ids.indexOf(id) + by;
      if (at >= 0 && at < ids.length) reorder(moveSession(ids, id, at));
    };
    return (
      <SortableCards ids={ids} onReorder={reorder}>
        {sessions.map((session) => (
          <SortableCard key={session.id} id={session.id}>
            {card(session, move(session.id))}
          </SortableCard>
        ))}
      </SortableCards>
    );
  };
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset is for form controls; this groups cards.
    <div
      ref={list}
      role="group"
      aria-label="Sessions"
      onKeyDown={(event) => {
        // An open menu's Escape bubbles here through React's tree, though its DOM is elsewhere.
        if (event.key === 'Escape' && event.currentTarget.contains(event.target as Node))
          onSelection({ kind: 'escape' });
      }}
    >
      {byActivity.map((project) => {
        const cards = inProject(project.name);
        return (
          <ProjectSessionsGroup
            key={project.name}
            project={project}
            projects={byActivity}
            closed={props.closedProjects.includes(project.name)}
            count={cards.length}
            onToggle={() => props.onToggleProject(project.name)}
            current={view.kind === 'project' && view.name === project.name}
            onOpen={() => onView({ kind: 'project', name: project.name })}
            urgency={projectUrgency(project.name, props.sessions)}
            onChanged={props.onProjectsChanged}
            onUnregistered={() => props.onProjectUnregistered(project.name)}
            starting={props.starting}
            onNewSession={props.onNewSession}
          >
            {projectCards(project.name, cards)}
          </ProjectSessionsGroup>
        );
      })}
      {(general.length > 0 || props.starting?.includes(GENERAL_PROJECT)) && (
        <div>
          <Muted size="xs" className="px-2">
            General
          </Muted>
          <div className="px-1">
            {general.map((session) => card(session))}
            <StartingSessions project={GENERAL_PROJECT} starting={props.starting} />
          </div>
        </div>
      )}
      {other.length > 0 && (
        <div>
          <Muted size="xs" className="px-2">
            Other
          </Muted>
          <div className="px-1">{other.map((session) => card(session))}</div>
        </div>
      )}
      {stranded.length > 0 && (
        <div data-testid="recoverable-sessions" className="mt-4">
          <div className="flex items-center justify-between px-2">
            <p className="text-xs font-medium text-state-waiting">Recoverable</p>
            {props.onRestoreAll && (
              <LiveActions>
                <Button
                  variant="ghost"
                  size="xs"
                  disabled={props.restoring}
                  onClick={props.onRestoreAll}
                >
                  <RotateCcw aria-hidden className={cn(props.restoring && 'animate-spin')} />
                  {props.restoring ? 'Restoring...' : 'Restore all'}
                </Button>
              </LiveActions>
            )}
          </div>
          <div className="px-1">{stranded.map((session) => card(session))}</div>
        </div>
      )}
      {active.length + stranded.length === 0 && (
        <Muted size="xs" className="px-2">
          {props.groups.visible.length ? 'No active sessions' : 'No visible projects'}
        </Muted>
      )}
      <ArchivedSection
        onBoard={props.onBoard}
        onSelectSession={(id) => onView({ kind: 'session', id })}
      />
    </div>
  );
}

import type { ProjectRow, ProjectSort, TreeRow } from '@mesa/core';
import { MoreHorizontal, SlidersHorizontal } from 'lucide-react';
import { type MouseEvent, useEffect, useRef, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { MenuRow } from '@/components/controls/MenuRow';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { projectSessions, useBotsContext } from '@/features/bots/useBots';
import type { ProjectAddRequest } from '@/features/projects/add/AddProjectMenu';
import { useSessionSelection } from '@/features/sessions/selection/useSessionSelection';
import { sidebarGroups, sidebarOrder } from '@/features/sessions/sidebar/sidebarGroups';
import { useUnfoldOnNewSession } from '@/features/sessions/sidebar/useUnfoldOnNewSession';
import type { SessionLocation } from '@/features/sessions/start/useStartSession';
import { useToggleSet } from '@/lib/useToggleSet';
import { useKeptWidth } from '@/lib/window/useKeptWidth';
import type { ReviewsView, WorkspaceView } from '@/lib/window/workspaceView';
import { railProjects } from './rail/railProjects';
import { SidebarRail } from './rail/SidebarRail';
import { useRailBots } from './rail/useRailBots';
import { SidebarLists } from './SidebarLists';
import { SidebarMoreMenu } from './SidebarMoreMenu';
import { SidebarTop } from './SidebarTop';
import { useSidebarPlaces } from './useSidebarPlaces';

/** The expanded sidebar's width bounds, default, and arrow-key step, in pixels. */
const SIDEBAR_WIDTH = { min: 200, max: 480, initial: 264, step: 16 };

/** `list` with `value` added, or removed when it is there. */
const toggled = (list: string[], value: string) =>
  list.includes(value) ? list.filter((entry) => entry !== value) : [...list, value];

/**
 * The active profile's sidebar: Search and the main places, fixed, over one scroll of the bots and
 * the projects with their sessions; collapsed, a rail of icons (SidebarRail). Session state comes
 * from the shared session workspace.
 */
export function WorkspaceSidebar(props: {
  view: WorkspaceView;
  onView: (view: WorkspaceView) => void;
  projects: readonly ProjectRow[];
  sessions: readonly TreeRow[];
  collapsed: boolean;
  onCollapse: () => void;
  searchShortcut: string;
  onSearch: () => void;
  sort: ProjectSort;
  onSort: (sort: ProjectSort) => void;
  onAddProject: (request: ProjectAddRequest) => void;
  onProjectsChanged: () => void;
  onProjectUnregistered: (name: string) => void;
  /** Where Reviews was left, which its row goes back to. */
  reviews?: ReviewsView;
  /** Sessions starting, by project (GENERAL_PROJECT for General), shown until they open. */
  starting?: readonly string[];
  onNewSession?: (project: string, kind: SessionLocation, parent?: string) => void;
  onArchiveSession?: (id: string) => void;
  /** Archives the selected sessions together, after one confirmation. */
  onArchiveSessions?: (ids: string[]) => void;
  /** Resumes every recoverable session. */
  onRestoreAll?: () => void;
  /** A restore runs, the launch's or Restore all's. */
  restoring?: boolean;
  onDependencySession?: (id: string) => void;
  /** Opens Share on a session, from its Shared mark. */
  onShareSession?: (id: string) => void;
  /** Puts a project's session cards in a new order (useReorderSessions). */
  onReorderSessions?: (project: string, ids: string[]) => void;
}) {
  const { view, onView, collapsed } = props;
  const [closedProjects, setClosedProjects] = useState<string[]>([]);
  const [compactSessions, setCompactSessions] = useState<string[]>([]);
  const [foldedCrew, toggleCrew] = useToggleSet();
  const [width, setWidth] = useKeptWidth('mesa.sidebar.width', SIDEBAR_WIDTH);
  const places = useSidebarPlaces(props);
  const bots = useBotsContext()?.bots;
  const railBots = useRailBots(view);
  const sessions = projectSessions(props.sessions, bots);
  const groups = sidebarGroups(props.projects, sessions);
  const order = sidebarOrder(groups, closedProjects);
  useUnfoldOnNewSession(groups.active, setClosedProjects);
  const selection = useSessionSelection(order, view.kind === 'session' ? view.id : undefined);
  const aside = useRef<HTMLElement>(null);
  // Pressed with the keyboard, the button gives way to the other layout's, which takes the focus.
  const pressed = useRef(false);
  const collapse = (event: MouseEvent) => {
    pressed.current = event.detail === 0;
    props.onCollapse();
  };
  useEffect(() => {
    if (!pressed.current) return;
    pressed.current = false;
    aside.current
      ?.querySelector<HTMLElement>(`[aria-label="${collapsed ? 'Expand' : 'Collapse'} sidebar"]`)
      ?.focus();
  }, [collapsed]);
  const openSettings = () => onView({ kind: 'preferences' });
  if (collapsed)
    return (
      <aside
        ref={aside}
        data-testid="workspace-sidebar"
        data-collapsed
        className="flex w-12 shrink-0 flex-col border-r bg-sidebar py-2"
      >
        <SidebarRail
          main={places.main}
          more={places.more}
          bots={railBots}
          projects={railProjects({ projects: groups.visible, sessions, view, onView })}
          onExpand={collapse}
          onSearch={props.onSearch}
          onSettings={openSettings}
        />
      </aside>
    );
  return (
    <aside
      ref={aside}
      data-testid="workspace-sidebar"
      data-collapsed={false}
      // Its empty space gives the keyboard back to the open session.
      data-returns-focus
      className="relative flex shrink-0 flex-col border-r bg-sidebar"
      style={{ width }}
    >
      <ResizeHandle
        label="Resize sidebar"
        edge="right"
        width={width}
        bounds={SIDEBAR_WIDTH}
        onWidth={setWidth}
      />
      <SidebarTop
        places={places.main}
        searchShortcut={props.searchShortcut}
        onSearch={props.onSearch}
        onCollapse={collapse}
      />
      <div
        data-testid="sidebar-scroll"
        // The group names stick to its very top.
        className="min-h-0 flex-1 overflow-y-auto px-2 pb-3 [scrollbar-gutter:stable]"
      >
        <SidebarLists
          sort={props.sort}
          onSort={props.onSort}
          onAddProject={props.onAddProject}
          onProjectsChanged={props.onProjectsChanged}
          onProjectUnregistered={props.onProjectUnregistered}
          groups={groups}
          sessions={sessions}
          onBoard={props.sessions.map((session) => session.id)}
          order={order}
          view={view}
          onView={onView}
          closedProjects={closedProjects}
          onToggleProject={(name) => setClosedProjects((current) => toggled(current, name))}
          compactSessions={compactSessions}
          onToggleCompact={(id) => setCompactSessions((current) => toggled(current, id))}
          foldedCrew={foldedCrew}
          onToggleCrew={toggleCrew}
          chosen={selection.ids}
          onSelection={selection.apply}
          onArchiveSessions={props.onArchiveSessions}
          onRestoreAll={props.onRestoreAll}
          restoring={props.restoring}
          starting={props.starting}
          onNewSession={props.onNewSession}
          onArchiveSession={props.onArchiveSession}
          onDependencySession={props.onDependencySession}
          onShareSession={props.onShareSession}
          onReorder={props.onReorderSessions}
        />
      </div>
      <div className="flex h-11 shrink-0 items-center gap-1 border-t px-2">
        <MenuRow
          data-testid="sidebar-settings"
          className="min-w-0 flex-1 gap-2.5 text-[13px]"
          onClick={openSettings}
        >
          <SlidersHorizontal aria-hidden className="text-muted-foreground" /> Settings
        </MenuRow>
        <SidebarMoreMenu places={places.more} side="top">
          <IconButton
            label="More"
            icon={MoreHorizontal}
            aria-current={places.more.some((place) => place.current) ? 'page' : undefined}
            className="aria-[current=page]:bg-picked aria-[current=page]:text-foreground"
          />
        </SidebarMoreMenu>
      </div>
    </aside>
  );
}

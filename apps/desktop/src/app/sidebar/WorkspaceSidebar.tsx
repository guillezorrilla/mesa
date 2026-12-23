import type { ProjectRow, ProjectSort, TreeRow } from '@mesa/core';
import { listedSession, type SidebarTabId } from '@mesa/core/browser';
import {
  ChevronLeft,
  ChevronRight,
  Clock3,
  Library,
  type LucideIcon,
  Map as MapIcon,
} from 'lucide-react';
import { Fragment, useEffect, useRef, useState } from 'react';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { Button } from '@/components/ui/button';
import { usePendingRuns } from '@/features/automations/runs/usePendingRuns';
import { projectSessions, useBotsContext } from '@/features/bots/useBots';
import { CloudLogsSection } from '@/features/logs/cloud/views/CloudLogsSection';
import type { ProjectAddRequest } from '@/features/projects/add/AddProjectMenu';
import { ProjectsSection } from '@/features/projects/sidebar/ProjectsSection';
import { ReviewsSection } from '@/features/prs/list/ReviewsSection';
import { liveReviews } from '@/features/prs/reviewSessions';
import { useSharedPrs } from '@/features/prs/usePrs';
import { COMMAND_ICONS } from '@/features/search/hitIcon';
import { useSessionSelection } from '@/features/sessions/selection/useSessionSelection';
import { sidebarGroups, sidebarOrder } from '@/features/sessions/sidebar/sidebarGroups';
import { useUnfoldOnNewSession } from '@/features/sessions/sidebar/useUnfoldOnNewSession';
import type { SessionLocation } from '@/features/sessions/start/useStartSession';
import { SIDEBAR_TAB_ICONS } from '@/features/sidebar/sidebarTabIcons';
import type { SidebarTabsSettings } from '@/features/sidebar/useSidebarTabs';
import type { PrRef } from '@/lib/client/projects/prs';
import { cn } from '@/lib/utils';
import { useKeptWidth } from '@/lib/window/useKeptWidth';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { SessionsTab } from './SessionsTab';
import { SidebarNavButton } from './SidebarNavButton';
import { SidebarTabs } from './SidebarTabs';

/** The expanded sidebar's width bounds, default, and arrow-key step, in pixels. */
const SIDEBAR_WIDTH = { min: 200, max: 480, initial: 264, step: 16 };

/** `list` with `value` added, or removed when it is there. */
const toggled = (list: string[], value: string) =>
  list.includes(value) ? list.filter((entry) => entry !== value) : [...list, value];

/** Project and session navigation for the active profile. Session state comes from the shared session workspace. */
export function WorkspaceSidebar(props: {
  view: WorkspaceView;
  onView: (view: WorkspaceView) => void;
  projects: readonly ProjectRow[];
  sessions: readonly TreeRow[];
  /** The visual alert's count (0 when it is off): the Sessions tab shows a dot while it is above 0. */
  waiting: number;
  collapsed: boolean;
  onCollapse: () => void;
  sort: ProjectSort;
  onSort: (sort: ProjectSort) => void;
  onAddProject: (request: ProjectAddRequest) => void;
  onProjectsChanged: () => void;
  onProjectUnregistered: (name: string) => void;
  /** The session and project last shown: the Sessions and Projects tabs go back to them. */
  lastSession?: string;
  lastProject?: string;
  /** The pull request last shown: the Reviews tab goes back to it while it is still listed. */
  lastPr?: PrRef;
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
  /** The tab bar's settings (useSidebarTabs), read once by the app. */
  tabBar: SidebarTabsSettings;
  /** Opens a tab from outside, hidden or not (Search, the Inbox); `at` makes each request new. */
  openTab?: { tab: SidebarTabId; at: number };
}) {
  const { view, onView, collapsed } = props;
  const [closedProjects, setClosedProjects] = useState<string[]>([]);
  const [compactSessions, setCompactSessions] = useState<string[]>([]);
  const [tab, setTab] = useState<SidebarTabId>('sessions');
  const { tabBar } = props;
  const { shown } = tabBar;
  // The app's one read of every project's PRs, so the tab can count them before it opens.
  const prs = useSharedPrs();
  const [width, setWidth] = useKeptWidth('mesa.sidebar.width', SIDEBAR_WIDTH);
  useEffect(() => {
    if (view.kind === 'project') setTab('projects');
    if (view.kind === 'session' || view.kind === 'sessions') setTab('sessions');
    if (view.kind === 'prs-setup' || view.kind === 'pr') setTab('reviews');
    if (view.kind === 'logs') setTab('logs');
  }, [view.kind]);
  const bots = useBotsContext()?.bots;
  const groups = sidebarGroups(props.projects, projectSessions(props.sessions, bots));
  const { visible, active, stranded } = groups;
  // The Bots group's, but for those a project lists too.
  const ofBots = props.sessions.filter(
    (row) =>
      row.managed &&
      row.bot &&
      listedSession(row) &&
      !active.includes(row) &&
      !stranded.includes(row),
  );
  const order = sidebarOrder(groups, closedProjects);
  useUnfoldOnNewSession(active, setClosedProjects);
  const selection = useSessionSelection(order, view.kind === 'session' ? view.id : undefined);
  /** The Sessions tab, back on the session last shown while it is still listed, else the first. */
  const openSessions = () => {
    setTab('sessions');
    if (view.kind === 'session') return;
    const listed = [...active, ...stranded, ...ofBots];
    const back = listed.find((session) => session.id === props.lastSession) ?? listed[0];
    onView(back ? { kind: 'session', id: back.id } : { kind: 'sessions' });
  };
  /** The Projects tab, back on the project last shown while it is still listed. */
  const openProjects = () => {
    setTab('projects');
    const last = visible.find((project) => project.name === props.lastProject);
    if (last && view.kind !== 'project') onView({ kind: 'project', name: last.name });
  };
  /** The Reviews tab, back on the pull request last shown while it is still listed. */
  const openReviews = () => {
    setTab('reviews');
    const last = props.lastPr;
    const listed = prs?.list.data?.prs.some(
      (pr) => pr.project === last?.project && pr.number === last?.number,
    );
    if (last && listed && view.kind !== 'pr') onView({ kind: 'pr', ...last });
  };
  const pendingRuns = usePendingRuns();
  /** The Logs tab, back on the Logs view as it was left (CloudLogsKeptScreen keeps it). */
  const openLogs = () => {
    setTab('logs');
    if (view.kind !== 'logs') onView({ kind: 'logs' });
  };
  const open: Record<SidebarTabId, () => void> = {
    sessions: openSessions,
    projects: openProjects,
    reviews: openReviews,
    logs: openLogs,
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: each request opens its tab once.
  useEffect(() => {
    if (!props.openTab) return;
    open[props.openTab.tab]();
    if (collapsed) props.onCollapse();
  }, [props.openTab]);
  // Hiding the open tab moves to Sessions; one opened while hidden (openTab) stays.
  const shownKey = shown.map((each) => each.id).join();
  const shownBefore = useRef(shownKey);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a change in the shown tabs moves.
  useEffect(() => {
    const was = shownBefore.current.split(',');
    shownBefore.current = shownKey;
    if (was.includes(tab) && !shownKey.split(',').includes(tab)) openSessions();
  }, [shownKey]);
  const nav = (label: string, icon: LucideIcon, target: WorkspaceView, count = 0) => (
    <SidebarNavButton
      label={label}
      icon={icon}
      target={target}
      view={view}
      onView={onView}
      count={count}
    />
  );
  return (
    <aside
      data-testid="workspace-sidebar"
      data-collapsed={collapsed}
      // The Sessions tab's empty space gives the keyboard back to the open session.
      data-returns-focus={tab === 'sessions' || undefined}
      className={cn('relative flex shrink-0 flex-col border-r bg-sidebar', collapsed && 'w-14')}
      style={collapsed ? undefined : { width }}
    >
      {!collapsed && (
        <ResizeHandle
          label="Resize sidebar"
          edge="right"
          width={width}
          bounds={SIDEBAR_WIDTH}
          onWidth={setWidth}
        />
      )}
      <div className="flex h-12 items-center border-b px-2">
        {!collapsed && (
          <SidebarTabs
            settings={tabBar}
            tab={tab}
            counts={{
              sessions: active.length + stranded.length + ofBots.length,
              reviews: prs?.toAct ?? 0,
            }}
            waiting={props.waiting}
            onTab={(id) => open[id]()}
          />
        )}
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
          onClick={props.onCollapse}
        >
          {collapsed ? <ChevronRight aria-hidden /> : <ChevronLeft aria-hidden />}
        </Button>
      </div>
      <nav
        aria-label="Workspace"
        className={cn(
          'min-h-0 flex-1 overflow-y-auto px-2 [scrollbar-gutter:stable]',
          // The group names stick to the very top.
          tab === 'sessions' && !collapsed ? 'pb-3' : 'py-3',
        )}
      >
        {collapsed ? (
          <div className="space-y-1">
            {shown.map(({ id, label }) =>
              id === 'sessions' ? (
                <Fragment key={id}>
                  {nav(label, COMMAND_ICONS.sessions, { kind: 'sessions' })}
                </Fragment>
              ) : (
                <CollapsedTab
                  key={id}
                  label={label}
                  icon={SIDEBAR_TAB_ICONS[id]}
                  onClick={() => {
                    open[id]();
                    props.onCollapse();
                  }}
                />
              ),
            )}
          </div>
        ) : tab === 'logs' ? (
          <CloudLogsSection view={view} onView={onView} />
        ) : tab === 'reviews' ? (
          prs && (
            <ReviewsSection
              prs={prs}
              onSetup={(row) => onView({ kind: 'prs-setup', project: row.project })}
              onOpen={(pr) => onView({ kind: 'pr', project: pr.project, number: pr.number })}
              current={view.kind === 'pr' ? view : undefined}
              reviewing={liveReviews(props.sessions)}
            />
          )
        ) : tab === 'projects' ? (
          <ProjectsSection
            projects={visible}
            touching={groups.touching}
            view={view}
            onView={onView}
            sort={props.sort}
            onSort={props.onSort}
            onAddProject={props.onAddProject}
            onProjectsChanged={props.onProjectsChanged}
            onProjectUnregistered={props.onProjectUnregistered}
          />
        ) : (
          <SessionsTab
            onAddProject={props.onAddProject}
            groups={groups}
            onBoard={props.sessions.map((session) => session.id)}
            order={order}
            view={view}
            onView={onView}
            closedProjects={closedProjects}
            onToggleProject={(name) => setClosedProjects((current) => toggled(current, name))}
            compactSessions={compactSessions}
            onToggleCompact={(id) => setCompactSessions((current) => toggled(current, id))}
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
        )}
      </nav>
      <div className="flex flex-wrap justify-around border-t px-2 py-2">
        {nav('Grid', COMMAND_ICONS.grid, { kind: 'grid' })}
        {nav('Vault', Library, { kind: 'vault' })}
        {nav('Map', MapIcon, { kind: 'map' })}
        {nav('Daily', Clock3, { kind: 'daily' })}
        {nav('Automations', COMMAND_ICONS.automations, { kind: 'automations' }, pendingRuns)}
        {nav('Doctor', COMMAND_ICONS.doctor, { kind: 'doctor' })}
        {nav('Shortcuts', COMMAND_ICONS.shortcuts, { kind: 'shortcuts' })}
      </div>
    </aside>
  );
}

/** A tab's button in the collapsed sidebar: it opens the tab and expands the sidebar. */
function CollapsedTab(props: { label: string; icon: LucideIcon; onClick: () => void }) {
  const Icon = props.icon;
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={props.label}
      title={props.label}
      onClick={props.onClick}
    >
      <Icon aria-hidden className="size-4" />
    </Button>
  );
}

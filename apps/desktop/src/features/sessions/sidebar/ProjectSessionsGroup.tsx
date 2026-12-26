import type { ProjectRow } from '@mesa/core';
import { ChevronDown, ChevronRight, MoreHorizontal, Pin } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { CountPill } from '@/components/figures/CountPill';
import { ProjectActionsMenu } from '@/features/projects/actions/ProjectActionsMenu';
import { ProjectContextMenu } from '@/features/projects/actions/ProjectContextMenu';
import { ProjectStateDot } from '@/features/projects/sidebar/ProjectStateDot';
import type { ProjectUrgency } from '@/features/projects/sidebar/projectUrgency';
import { useAct } from '@/lib/calls/useAct';
import { LiveActions } from '@/lib/place/LiveActions';
import { nameColor } from '@/lib/text/nameColor';
import { cn } from '@/lib/utils';
import { ProjectNewSessionMenu } from '../start/ProjectNewSessionMenu';
import { StartingSessions } from '../start/StartingSessions';
import type { SessionLocation } from '../start/useStartSession';

/**
 * One project in the sidebar: its arrow folds its session cards, its name opens its page, and its
 * actions and + show on hover (right-click has the actions too). A busy project (sessions open or
 * starting) reads bright with its most pressing state and its count, its cards hung from a rail in
 * the project's own color, and its header stays in view while its cards scroll; an empty one stays
 * quiet, and a pinned one has a pin. While one of its cards is dragged, the rail tints to show where it can go.
 */
export function ProjectSessionsGroup(props: {
  project: ProjectRow;
  /** Every project its + can start in instead. */
  projects: readonly ProjectRow[];
  closed: boolean;
  onToggle: () => void;
  /** Its page is the view shown. */
  current: boolean;
  onOpen: () => void;
  urgency?: ProjectUrgency;
  onChanged: () => void;
  onUnregistered: () => void;
  starting?: readonly string[];
  onNewSession?: (project: string, kind: SessionLocation, parent?: string) => void;
  /** How many session cards it has. */
  count: number;
  /** The project's session cards. */
  children: ReactNode;
}) {
  const { project, closed, count, urgency } = props;
  const { acting, act } = useAct();
  const startingHere = (props.starting ?? []).includes(project.name);
  const busy = count > 0 || startingHere;
  const onStart = (kind: SessionLocation) => props.onNewSession?.(project.name, kind);
  const onTerminal = () => onStart('terminal');
  const Chevron = closed ? ChevronRight : ChevronDown;
  return (
    <div
      className={busy && !closed ? 'mb-3' : 'mb-0.5'}
      data-testid="sidebar-project-group"
      data-project={project.name}
    >
      <div
        className={cn(
          'group/project flex items-center gap-0.5 text-[13px] text-muted-foreground',
          busy &&
            // Under the Projects group's own name (SidebarGroup), which sticks above it.
            'sticky top-9 z-10 bg-sidebar',
        )}
      >
        <button
          type="button"
          data-testid="sidebar-project-fold"
          aria-label={`${closed ? 'Expand' : 'Collapse'} ${project.label} sessions`}
          aria-expanded={!closed}
          className="flex size-6 shrink-0 items-center justify-center rounded-md hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
          onClick={props.onToggle}
        >
          <Chevron aria-hidden className="size-3" />
        </button>
        <ProjectContextMenu
          project={project}
          onChanged={props.onChanged}
          onUnregistered={props.onUnregistered}
          onTerminal={onTerminal}
        >
          <button
            type="button"
            data-testid="sidebar-project"
            aria-current={props.current ? 'page' : undefined}
            title={project.path}
            className="flex h-7 min-w-0 flex-1 items-center gap-1.5 rounded-md px-1.5 text-left hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring aria-[current=page]:bg-picked aria-[current=page]:text-foreground"
            onClick={props.onOpen}
          >
            <span
              className={cn('truncate', busy && 'font-semibold text-foreground tracking-tight')}
            >
              {project.label}
            </span>
            {project.pinned && (
              <span role="img" aria-label="Pinned" title="Pinned" className="shrink-0">
                <Pin aria-hidden className="size-3 text-muted-foreground" />
              </span>
            )}
            {urgency && <ProjectStateDot urgency={urgency} />}
          </button>
        </ProjectContextMenu>
        {count > 0 && (
          <CountPill
            count={count}
            className="bg-muted font-medium text-[11px] text-muted-foreground leading-4 tabular-nums"
          />
        )}
        {/* No room of their own until they show, so the count stays at the edge. */}
        <span className="flex max-w-0 shrink-0 items-center overflow-hidden focus-within:max-w-none focus-within:overflow-visible group-hover/project:max-w-none group-hover/project:overflow-visible has-[[data-state=open]]:max-w-none">
          <LiveActions>
            <ProjectActionsMenu
              project={project}
              acting={acting}
              act={act}
              onChanged={props.onChanged}
              onUnregistered={props.onUnregistered}
              onTerminal={onTerminal}
            >
              <IconButton
                label={`Actions for ${project.label}`}
                icon={MoreHorizontal}
                size="icon-xs"
              />
            </ProjectActionsMenu>
            <ProjectNewSessionMenu project={project} projects={props.projects} onStart={onStart} />
          </LiveActions>
        </span>
      </div>
      {((count > 0 && !closed) || startingHere) && (
        <div
          className="mt-1 ml-3 space-y-1 rounded-r-md border-l-2 pl-2 transition-colors has-[[data-dragging]]:bg-accent/40"
          style={{
            borderColor: `color-mix(in oklch, ${nameColor(project.name)} 45%, transparent)`,
          }}
        >
          {!closed && props.children}
          <StartingSessions project={project.name} starting={props.starting} />
        </div>
      )}
    </div>
  );
}

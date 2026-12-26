import type { ProjectRow, TreeRow } from '@mesa/core';
import { ProjectStateDot } from '@/features/projects/sidebar/ProjectStateDot';
import { byUrgency } from '@/features/projects/sidebar/projectUrgency';
import { initials } from '@/lib/text/initials';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import type { RailItem } from './RailCapped';

/** Two letters for a project: its first two words' initials, or one word's first two letters. */
const monogram = (label: string) => {
  const letters = initials(label);
  return letters.length > 1 ? letters : label.slice(0, 2).toUpperCase();
};

/**
 * The rail's projects, the most pressing first, each a monogram with its state's dot. One opens its
 * most pressing session, or its page when it has none.
 */
export function railProjects(props: {
  projects: readonly ProjectRow[];
  sessions: readonly TreeRow[];
  view: WorkspaceView;
  onView: (view: WorkspaceView) => void;
}): RailItem[] {
  const { sessions, view, onView } = props;
  const shown = view.kind === 'session' && sessions.find((row) => row.id === view.id);
  const current = view.kind === 'project' ? view.name : shown ? shown.project : undefined;
  return byUrgency(props.projects, sessions).map(({ project, urgency }) => ({
    id: project.name,
    mark: (
      <span className="relative flex size-7 shrink-0 items-center justify-center rounded-md bg-foreground/7 font-semibold text-[11px] text-foreground">
        {monogram(project.label)}
        {urgency && (
          <ProjectStateDot
            urgency={urgency}
            className="absolute -right-0.5 -bottom-0.5 size-2 ring-2 ring-sidebar"
          />
        )}
      </span>
    ),
    label: project.label,
    line: urgency?.line,
    current: current === project.name,
    open: () =>
      onView(
        urgency
          ? { kind: 'session', id: urgency.session }
          : { kind: 'project', name: project.name },
      ),
  }));
}

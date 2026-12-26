import type { ProjectRow, TreeRow } from '@mesa/core';
import { ArrowLeft } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { KeptScreen } from '@/components/layout/KeptScreen';
import { Button } from '@/components/ui/button';
import { ProjectFilterField } from '@/features/projects/filter/ProjectFilterField';
import type { ReviewsView, WorkspaceView } from '@/lib/window/workspaceView';
import { ProjectQueue } from './list/ProjectQueue';
import { type QueueLook, type QueueProps, ReviewsQueue } from './list/ReviewsQueue';
import { useSharedPrs } from './usePrs';

/**
 * Reviews: the queue of every project's pull requests, or one project's, and in its place the pull
 * request picked, or a setup, with the way back to the queue as it was left.
 */
export function ReviewsScreen(props: {
  view: ReviewsView;
  onView: (view: WorkspaceView) => void;
  /** The project the list is narrowed to, empty for all. */
  project: string;
  onProject: (project: string) => void;
  sessions: readonly TreeRow[];
  projects?: readonly ProjectRow[];
  /** The picked pull request or setup. */
  children: ReactNode;
}) {
  const { view, onView, project } = props;
  const prs = useSharedPrs();
  const list = prs?.list.data;
  const [look, setLook] = useState<QueueLook>({ tab: 'all', query: '' });
  // Every project's list has no Everyone, and the next project's is read only when it is opened.
  if (!project && look.tab === 'everyone') setLook({ ...look, tab: 'all' });
  const queue: QueueProps = {
    look,
    onLook: setLook,
    picker: (
      <ProjectFilterField
        id="reviews-project"
        names={[
          ...(list?.prs ?? []).map((pr) => pr.project),
          ...(list?.blocked ?? []).map((row) => row.project),
          ...(list?.problems ?? []).map((row) => row.project),
          ...(list?.missing ?? []).map((row) => row.project),
          ...(list?.quiet ?? []),
        ]}
        value={project}
        onChange={props.onProject}
      />
    ),
    sessions: props.sessions,
    agentOf: (name) => props.projects?.find((row) => row.name === name)?.agent,
    onOpen: (pr, step) =>
      onView({
        kind: 'pr',
        project: pr.project,
        number: pr.number,
        ...(step === 'open' ? {} : { at: step }),
      }),
    onSetup: (row) => onView({ kind: 'prs-setup', project: row.project }),
  };
  return (
    <div data-testid="reviews-screen" className="h-full">
      {/* The list stays as it is under what was opened from it. */}
      <KeptScreen shown={view.kind === 'reviews'}>
        {project ? (
          <ProjectQueue key={project} project={project} {...queue} />
        ) : (
          prs && <ReviewsQueue prs={prs} {...queue} />
        )}
      </KeptScreen>
      {/* A pull request has the whole screen, and its own way back in its head. */}
      {view.kind === 'pr' && props.children}
      {view.kind === 'prs-setup' && (
        <div className="h-full overflow-auto px-6 pt-3 pb-5">
          <Button
            variant="ghost"
            size="sm"
            data-testid="back-to-reviews"
            className="-ml-2 mb-2 text-muted-foreground"
            onClick={() => onView({ kind: 'reviews', ...(project ? { project } : {}) })}
          >
            <ArrowLeft aria-hidden /> Reviews
          </Button>
          {props.children}
        </div>
      )}
    </div>
  );
}

import type { PrRow, PrSetupRow, TreeRow } from '@mesa/core';
import type { ReactNode } from 'react';
import { ListPane } from '@/components/layout/ListPane';
import { CenteredState } from '@/components/status/CenteredState';
import { ProjectFilterField } from '@/features/projects/filter/ProjectFilterField';
import { useProjectFilter } from '@/features/projects/filter/useProjectFilter';
import type { ReviewsView, WorkspaceView } from '@/lib/window/workspaceView';
import { ProjectReviews } from './list/ProjectReviews';
import { ReviewsSection } from './list/ReviewsSection';
import { liveReviews } from './reviewSessions';
import { useSharedPrs } from './usePrs';

/**
 * Reviews: every project's pull requests at the left, or one project's, and the one picked, or a
 * setup, beside them.
 */
export function ReviewsScreen(props: {
  view: ReviewsView;
  onView: (view: WorkspaceView) => void;
  sessions: readonly TreeRow[];
  /** The picked pull request or setup. */
  children: ReactNode;
}) {
  const { view, onView } = props;
  const prs = useSharedPrs();
  // A pull request opened from the list leaves the list as narrowed.
  const [project, setProject] = useProjectFilter(view.kind === 'reviews' ? view : undefined);
  const list = prs?.list.data;
  const shared = {
    onSetup: (row: PrSetupRow) => onView({ kind: 'prs-setup', project: row.project }),
    onOpen: (pr: PrRow) => onView({ kind: 'pr', project: pr.project, number: pr.number }),
    current: view.kind === 'pr' ? view : undefined,
    reviewing: liveReviews(props.sessions),
  };
  return (
    <div data-testid="reviews-screen" className="flex h-full min-h-0">
      <ListPane label="Reviews">
        <div className="flex h-full flex-col gap-3">
          <ProjectFilterField
            id="reviews-project"
            names={[
              ...(list?.prs ?? []).map((pr) => pr.project),
              ...(list?.blocked ?? []).map((row) => row.project),
              ...(list?.problems ?? []).map((row) => row.project),
              ...(list?.quiet ?? []),
            ]}
            value={project}
            onChange={setProject}
          />
          <div className="min-h-0 flex-1">
            {project ? (
              <ProjectReviews key={project} project={project} {...shared} />
            ) : (
              prs && <ReviewsSection prs={prs} {...shared} />
            )}
          </div>
        </div>
      </ListPane>
      <div className="min-w-0 flex-1 overflow-auto px-6 py-5">
        {view.kind === 'reviews' ? (
          <CenteredState message="Pick a pull request to review it" />
        ) : (
          props.children
        )}
      </div>
    </div>
  );
}

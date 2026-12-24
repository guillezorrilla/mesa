import type { TreeRow } from '@mesa/core';
import type { ReactNode } from 'react';
import { ListPane } from '@/components/layout/ListPane';
import { CenteredState } from '@/components/status/CenteredState';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { ReviewsSection } from './list/ReviewsSection';
import { liveReviews } from './reviewSessions';
import { useSharedPrs } from './usePrs';

/** The views Reviews shows: its list alone, one pull request, or a provider's setup. */
export type ReviewsView = Extract<WorkspaceView, { kind: 'reviews' | 'pr' | 'prs-setup' }>;

export const isReviews = (view: WorkspaceView): view is ReviewsView =>
  view.kind === 'reviews' || view.kind === 'pr' || view.kind === 'prs-setup';

/** Reviews: every project's pull requests at the left, and the one picked, or a setup, beside them. */
export function ReviewsScreen(props: {
  view: ReviewsView;
  onView: (view: WorkspaceView) => void;
  sessions: readonly TreeRow[];
  /** The picked pull request or setup. */
  children: ReactNode;
}) {
  const { view, onView } = props;
  const prs = useSharedPrs();
  return (
    <div data-testid="reviews-screen" className="flex h-full min-h-0">
      <ListPane label="Reviews">
        {prs && (
          <ReviewsSection
            prs={prs}
            onSetup={(row) => onView({ kind: 'prs-setup', project: row.project })}
            onOpen={(pr) => onView({ kind: 'pr', project: pr.project, number: pr.number })}
            current={view.kind === 'pr' ? view : undefined}
            reviewing={liveReviews(props.sessions)}
          />
        )}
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

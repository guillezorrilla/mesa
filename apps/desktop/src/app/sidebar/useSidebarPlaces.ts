import type { LucideIcon } from 'lucide-react';
import { Clock3, Library, ListChecks, Map as MapIcon } from 'lucide-react';
import { useState } from 'react';
import { usePendingRuns } from '@/features/automations/runs/usePendingRuns';
import { prKey } from '@/features/prs/prKey';
import { type Prs, useSharedPrs } from '@/features/prs/usePrs';
import { COMMAND_ICONS } from '@/features/search/hitIcon';
import { isReviews, type ReviewsView, type WorkspaceView } from '@/lib/window/workspaceView';

/** A destination of the sidebar, as a row, a rail icon or a More item. */
export type SidebarPlace = {
  id: string;
  label: string;
  icon: LucideIcon;
  current: boolean;
  /** What waits there for the person; none at 0. */
  count?: number;
  open: () => void;
};

/**
 * Whether the pull request Reviews was left on has gone from `prs`. One that never was there, of a
 * project's All open PRs, has not, nor has one of a project that could not be read this time.
 */
function useHasGone(reviews: ReviewsView | undefined, prs: Prs | undefined) {
  const [listed, setListed] = useState<string>();
  const list = prs?.list.data;
  if (reviews?.kind !== 'pr' || !list) return false;
  const key = prKey(reviews);
  const isListed = list.prs.some((pr) => prKey(pr) === key);
  if (isListed && listed !== key) setListed(key);
  const unread = list.problems.some(({ project }) => project === reviews.project);
  return !isListed && !unread && listed === key;
}

/**
 * Where the sidebar goes, the same expanded and collapsed: `main`, the fixed block's rows, and
 * `more`, the ones its More menu holds.
 */
export function useSidebarPlaces(props: {
  view: WorkspaceView;
  onView: (view: WorkspaceView) => void;
  /** Where Reviews was left: its row goes back there, or to the list from Reviews itself. */
  reviews?: ReviewsView;
}): { main: SidebarPlace[]; more: SidebarPlace[] } {
  const { view, onView, reviews } = props;
  // The app's one read of every project's PRs, so the row can count them before it opens.
  const prs = useSharedPrs();
  const hasGone = useHasGone(reviews, prs);
  const pendingRuns = usePendingRuns();
  const place = (id: string, label: string, icon: LucideIcon, target: WorkspaceView) => ({
    id,
    label,
    icon,
    current: view.kind === target.kind,
    open: () => onView(target),
  });
  const openReviews = () =>
    onView(reviews && !hasGone && !isReviews(view) ? reviews : { kind: 'reviews' });
  return {
    main: [
      place('tasks', 'Tasks', ListChecks, { kind: 'tasks' }),
      {
        ...place('reviews', 'Reviews', COMMAND_ICONS.reviews, { kind: 'reviews' }),
        current: isReviews(view),
        count: prs?.toAct,
        open: openReviews,
      },
      {
        ...place('automations', 'Automations', COMMAND_ICONS.automations, { kind: 'automations' }),
        count: pendingRuns,
      },
    ],
    more: [
      place('vault', 'Vault', Library, { kind: 'vault' }),
      place('map', 'Map', MapIcon, { kind: 'map' }),
      place('daily', 'Daily', Clock3, { kind: 'daily' }),
      place('logs', 'Logs', COMMAND_ICONS.logs, { kind: 'logs' }),
      place('doctor', 'Doctor', COMMAND_ICONS.doctor, { kind: 'doctor' }),
      place('shortcuts', 'Shortcuts', COMMAND_ICONS.shortcuts, { kind: 'shortcuts' }),
    ],
  };
}

/** A place's name with what waits there, for a screen reader and the rail's tooltip. */
export const placeLabel = ({ label, count }: SidebarPlace) =>
  count ? `${label}, ${count} waiting` : label;

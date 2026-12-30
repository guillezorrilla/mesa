import type { LucideIcon } from 'lucide-react';
import { Library, ListChecks } from 'lucide-react';
import { usePendingRuns } from '@/features/automations/runs/usePendingRuns';
import { useHasGone } from '@/features/prs/useHasGone';
import { useSharedPrs } from '@/features/prs/usePrs';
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
  beta?: boolean;
  open: () => void;
};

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
      place('logs', 'Cloud logs', COMMAND_ICONS.logs, { kind: 'logs' }),
      { ...place('api', 'API Studio', COMMAND_ICONS.api, { kind: 'api' }), beta: true },
    ],
    more: [
      place('vault', 'Vault', Library, { kind: 'vault' }),
      place('doctor', 'Doctor', COMMAND_ICONS.doctor, { kind: 'doctor' }),
      place('shortcuts', 'Shortcuts', COMMAND_ICONS.shortcuts, { kind: 'shortcuts' }),
    ],
  };
}

/** A place's name with what waits there, for a screen reader and the rail's tooltip. */
export const placeLabel = ({ label, count, beta }: SidebarPlace) =>
  beta ? `${label}, Beta` : count ? `${label}, ${count} waiting` : label;

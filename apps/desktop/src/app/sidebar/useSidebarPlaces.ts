import type { LucideIcon } from 'lucide-react';
import { Clock3, Library, ListChecks, Map as MapIcon } from 'lucide-react';
import { usePendingRuns } from '@/features/automations/runs/usePendingRuns';
import { useSharedPrs } from '@/features/prs/usePrs';
import { COMMAND_ICONS } from '@/features/search/hitIcon';
import type { PrRef } from '@/lib/client/projects/prs';
import { isReviews, type WorkspaceView } from '@/lib/window/workspaceView';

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
 * Where the sidebar goes, the same expanded and collapsed: `main`, the fixed block's rows, and
 * `more`, the ones its More menu holds.
 */
export function useSidebarPlaces(props: {
  view: WorkspaceView;
  onView: (view: WorkspaceView) => void;
  /** The pull request last shown: Reviews goes back to it while it is still open and listed. */
  lastPr?: PrRef;
}): { main: SidebarPlace[]; more: SidebarPlace[] } {
  const { view, onView, lastPr } = props;
  // The app's one read of every project's PRs, so the row can count them before it opens.
  const prs = useSharedPrs();
  const pendingRuns = usePendingRuns();
  const place = (id: string, label: string, icon: LucideIcon, target: WorkspaceView) => ({
    id,
    label,
    icon,
    current: view.kind === target.kind,
    open: () => onView(target),
  });
  const openReviews = () => {
    const listed = prs?.list.data?.prs.some(
      (pr) => pr.turn !== 'done' && pr.project === lastPr?.project && pr.number === lastPr?.number,
    );
    onView(lastPr && listed && !isReviews(view) ? { kind: 'pr', ...lastPr } : { kind: 'reviews' });
  };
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

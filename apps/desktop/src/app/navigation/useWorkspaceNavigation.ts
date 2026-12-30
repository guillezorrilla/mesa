import { useCallback, useEffect, useState } from 'react';
import type { StudioWindow } from '@/features/api/window/useStudioWindow';
import { useProjectFilter } from '@/features/projects/filter/useProjectFilter';
import type { SettingsCategory } from '@/features/settings/categories';
import { usePlace } from '@/lib/place/usePlace';
import { useLatest } from '@/lib/useLatest';
import { isReviews, type ReviewsView, type WorkspaceView } from '@/lib/window/workspaceView';
import type { Overlay } from './navigation';

/**
 * Where the workspace is: the view in the main pane, the overlay open over it, and the view held
 * back while the open project has unsaved file edits. `navigate` opens an overlay for the views
 * that are one, and asks before leaving a project with unsaved files. API Studio in a window of its
 * own is no view: going there puts that window in front.
 */
export function useWorkspaceNavigation(studio: Pick<StudioWindow, 'side' | 'focus'>) {
  const [view, setView] = useState<WorkspaceView>({ kind: 'sessions' });
  const [apiDirty, setApiDirty] = useState(false);
  const [filesDirty, setFilesDirty] = useState(false);
  /** Whether an open file of any project or session has edits that are not on disk. */
  const [unsaved, setUnsaved] = useState(false);
  /** Where the person was going when unsaved file edits held them back. */
  const [leave, setLeave] = useState<() => void>();
  const { guard } = usePlace();
  /** Asks before `go` leaves the project, which ends its unsaved file edits. */
  const holdBack = useCallback(
    (go: () => void) =>
      setLeave(() => () => {
        setFilesDirty(false);
        go();
      }),
    [],
  );
  // Where Reviews is, or was left: its screen is kept there while another shows.
  const [reviews, setReviews] = useState<ReviewsView>();
  if (isReviews(view)) {
    if (view !== reviews) setReviews(view);
  } else if (reviews?.kind === 'pr' && reviews.at)
    // Landed there once: coming back stays where the person went from there.
    setReviews({ kind: 'pr', project: reviews.project, number: reviews.number });
  // The project Reviews is narrowed to, kept while a pull request or another screen shows.
  const [reviewsProject, setReviewsProject] = useProjectFilter(
    view.kind === 'reviews' ? view : undefined,
  );
  const go = useCallback(
    (next: WorkspaceView) => {
      if (
        filesDirty &&
        view.kind === 'project' &&
        (next.kind !== 'project' || next.name !== view.name || next.tab)
      )
        holdBack(() => setView(next));
      else setView(next);
    },
    [filesDirty, holdBack, view],
  );
  // API Studio leaves for its own window to what was open before it, and comes back into view. Not the
  // company guide: it fills the window, and closes to where it was opened, which may be Studio.
  const [besideApi, setBesideApi] = useState<WorkspaceView>({ kind: 'sessions' });
  const [apart, setApart] = useState(false);
  if (view.kind !== 'api' && view.kind !== 'company' && view !== besideApi) setBesideApi(view);
  if (!!studio.side !== apart) {
    setApart(!!studio.side);
    if (studio.side) setView(besideApi);
    else go({ kind: 'api' });
  }
  const [overlay, setOverlay] = useState<Overlay>();
  const [settings, setSettings] = useState<{ category: SettingsCategory; project?: string }>();
  // What the company guide, which fills the window, was opened over.
  const [beforeGuide, setBeforeGuide] = useState<{ view: WorkspaceView; settings: boolean }>();
  const navigate = useCallback(
    (next: WorkspaceView) => {
      if (next.kind === 'usage' || next.kind === 'inbox' || next.kind === 'shortcuts') {
        setOverlay(next.kind);
        return;
      }
      if (next.kind === 'preferences') {
        setSettings(undefined);
        setOverlay('settings');
        return;
      }
      if (next.kind === 'company' && view.kind !== 'company')
        setBeforeGuide({ view, settings: overlay === 'settings' });
      setOverlay(undefined);
      if (next.kind === 'api' && studio.side) {
        studio.focus();
        return;
      }
      go(next);
    },
    [go, overlay, studio, view],
  );
  // Another place is another tree, which would drop every open file's edits too.
  const holds = apiDirty || unsaved || (filesDirty && view.kind === 'project');
  useEffect(() => {
    if (!holds) return;
    guard.current = holdBack;
    return () => {
      guard.current = undefined;
    };
  }, [guard, holds, holdBack]);
  const latest = useLatest(navigate);
  /** Stable: always the latest `navigate`, for listeners and work that finishes later. */
  const navigateLatest = useCallback((next: WorkspaceView) => latest.current(next), [latest]);
  /** Opens Settings on `category`, and Projects on `project`. */
  const openSettings = useCallback((category: SettingsCategory, project?: string) => {
    setSettings({ category, project });
    setOverlay('settings');
  }, []);
  /** Back to where the person was, in Settings too when the guide was opened there. */
  const closeGuide = () => {
    navigate(beforeGuide?.view ?? { kind: 'sessions' });
    if (beforeGuide?.settings) openSettings('organization');
  };
  /** Goes on without the unsaved file edits: to the held-back view, or out of the app. */
  const discardPending = () => {
    leave?.();
    setLeave(undefined);
  };
  return {
    view,
    setView,
    navigate,
    navigateLatest,
    overlay,
    setOverlay,
    settings,
    openSettings,
    closeGuide,
    filesDirty,
    setFilesDirty,
    setUnsaved,
    setApiDirty,
    /**
     * Asks before `go`, which ends every screen; undefined while no edit would be lost. The edits
     * count as unsaved until then, as a quit can still be cancelled.
     */
    askFirst: holds ? (go: () => void) => setLeave(() => go) : undefined,
    /** Whether it asks before unsaved file edits are lost. */
    leaving: Boolean(leave),
    discardPending,
    /** Stays on the project, keeping its unsaved file edits. */
    cancelPending: () => setLeave(undefined),
    reviews,
    reviewsProject,
    setReviewsProject,
  };
}

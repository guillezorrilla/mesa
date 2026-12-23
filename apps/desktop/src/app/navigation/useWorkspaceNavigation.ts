import { useCallback, useEffect, useRef, useState } from 'react';
import type { SettingsCategory } from '@/features/settings/categories';
import type { PrRef } from '@/lib/client/projects/prs';
import { usePlace } from '@/lib/place/usePlace';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import type { Overlay } from './navigation';

/**
 * Where the workspace is: the view in the main pane, the overlay open over it, and the view held
 * back while the open project has unsaved file edits. `navigate` opens an overlay for the views
 * that are one, and asks before leaving a project with unsaved files.
 */
export function useWorkspaceNavigation() {
  const [view, setView] = useState<WorkspaceView>({ kind: 'sessions' });
  const [filesDirty, setFilesDirty] = useState(false);
  /** Where the person was going when unsaved file edits held them back. */
  const [leave, setLeave] = useState<() => void>();
  const { guard } = usePlace();
  // The session, project and pull request last shown, so going back to one keeps it.
  const [lastSession, setLastSession] = useState<string>();
  const [lastProject, setLastProject] = useState<string>();
  const [lastPr, setLastPr] = useState<PrRef>();
  useEffect(() => {
    if (view.kind === 'session') setLastSession(view.id);
    if (view.kind === 'project') setLastProject(view.name);
    if (view.kind === 'pr') setLastPr({ project: view.project, number: view.number });
  }, [view]);
  // Each pull request's detail tab last picked, by project#number, while the app runs.
  const [prTabs, setPrTabs] = useState<Record<string, string>>({});
  const setPrTab = useCallback(
    (key: string, tab: string) => setPrTabs((tabs) => ({ ...tabs, [key]: tab })),
    [],
  );
  const [overlay, setOverlay] = useState<Overlay>();
  const [settingsCategory, setSettingsCategory] = useState<SettingsCategory>();
  // What the company guide, which fills the window, was opened over.
  const [beforeGuide, setBeforeGuide] = useState<{ view: WorkspaceView; settings: boolean }>();
  const navigate = useCallback(
    (next: WorkspaceView) => {
      if (next.kind === 'usage' || next.kind === 'inbox' || next.kind === 'shortcuts') {
        setOverlay(next.kind);
        return;
      }
      if (next.kind === 'preferences') {
        setSettingsCategory(undefined);
        setOverlay('settings');
        return;
      }
      if (next.kind === 'company' && view.kind !== 'company')
        setBeforeGuide({ view, settings: overlay === 'settings' });
      setOverlay(undefined);
      if (
        filesDirty &&
        view.kind === 'project' &&
        (next.kind !== 'project' || next.name !== view.name)
      )
        setLeave(() => () => setView(next));
      else setView(next);
    },
    [filesDirty, overlay, view],
  );
  // Another place is another tree, which would drop the edits too.
  const holds = filesDirty && view.kind === 'project';
  useEffect(() => {
    if (!holds) return;
    guard.current = (go) => setLeave(() => go);
    return () => {
      guard.current = undefined;
    };
  }, [guard, holds]);
  const navigateRef = useRef(navigate);
  useEffect(() => {
    navigateRef.current = navigate;
  });
  /** Stable: always the latest `navigate`, for listeners and work that finishes later. */
  const navigateLatest = useCallback((next: WorkspaceView) => navigateRef.current(next), []);
  /** Opens Settings on `category`. */
  const openSettings = useCallback((category: SettingsCategory) => {
    setSettingsCategory(category);
    setOverlay('settings');
  }, []);
  /** Back to where the person was, in Settings too when the guide was opened there. */
  const closeGuide = () => {
    navigate(beforeGuide?.view ?? { kind: 'sessions' });
    if (beforeGuide?.settings) openSettings('organization');
  };
  /** Leaves the project for the held-back view, dropping its unsaved file edits. */
  const discardPending = () => {
    setFilesDirty(false);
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
    settingsCategory,
    openSettings,
    closeGuide,
    filesDirty,
    setFilesDirty,
    /** Whether it asks before unsaved file edits are lost. */
    leaving: Boolean(leave),
    discardPending,
    /** Stays on the project, keeping its unsaved file edits. */
    cancelPending: () => setLeave(undefined),
    lastSession,
    lastProject,
    lastPr,
    prTabs,
    setPrTab,
  };
}

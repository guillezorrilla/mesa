import type { TreeRow } from '@mesa/core';
import { DEFAULT_SHORTCUTS, GENERAL_PROJECT } from '@mesa/core/browser';
import { useCallback, useRef, useState } from 'react';
import { useStudioWindow } from '@/features/api/window/useStudioWindow';
import { useBotKeys } from '@/features/bots/places/useBotKeys';
import { useBotsTour } from '@/features/bots/tour/useBotsTour';
import { useBots } from '@/features/bots/useBots';
import { useNativeNotifications } from '@/features/notifications/useNativeNotifications';
import { useVisualAlert } from '@/features/notifications/useVisualAlert';
import { companyOf, unusable } from '@/features/organization/company';
import { useSignIn } from '@/features/organization/useSignIn';
import { usePhoneListenerOnLaunch } from '@/features/phone/usePhoneListenerOnLaunch';
import { usePhonePush } from '@/features/phone/usePhonePush';
import { useDiscoveryOffer } from '@/features/projects/discovery/useDiscoveryOffer';
import { nearestProject } from '@/features/projects/sidebar/nearestProject';
import { useSortedProjects } from '@/features/projects/sidebar/useSortedProjects';
import { usePrs } from '@/features/prs/usePrs';
import { useSearchPalette } from '@/features/search/useSearchPalette';
import { useRestoreSessions } from '@/features/sessions/awake/useRestoreSessions';
import { sidebarGroups } from '@/features/sessions/sidebar/sidebarGroups';
import { useReorderSessions } from '@/features/sessions/sidebar/useReorderSessions';
import { type SessionLocation, useStartSession } from '@/features/sessions/start/useStartSession';
import { useUnread } from '@/features/sessions/useUnread';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';
import { useEvery } from '@/lib/time/useEvery';
import { useExternalLinks } from '../navigation/useExternalLinks';
import { useInitialView } from '../navigation/useInitialView';
import { useMesaLinks } from '../navigation/useMesaLinks';
import { useWorkspaceNavigation } from '../navigation/useWorkspaceNavigation';
import { useAppearance } from '../useAppearance';
import { useCloseGuard } from '../useCloseGuard';
import { useGlobalShortcuts } from '../useGlobalShortcuts';
import { useNewProjects } from '../useNewProjects';
import { useBackgroundWork } from './useBackgroundWork';
import { usePaletteChoice } from './usePaletteChoice';
import { useSessionRequests } from './useSessionRequests';
import { useWorkspaceDialogs } from './useWorkspaceDialogs';

/** How often the settings are read again, so one the company changes or breaks shows. */
const CONFIG_EVERY_MS = 60_000;

/** The window's state: the reads every screen shares, where the workspace is, and what it does. */
export function useAppShell() {
  const studio = useStudioWindow();
  const workspace = useWorkspaceNavigation(studio);
  const { view, setView, navigate, navigateLatest, overlay, setOverlay } = workspace;
  const [sessions, setSessions] = useState<TreeRow[]>([]);
  const bots = useBots({ sessions, navigateLatest });
  const search = useSearchPalette();
  const requests = useSessionRequests(navigate);
  const dialogs = useWorkspaceDialogs();
  const profileMenu = useRef<HTMLDetailsElement>(null);
  const { live, machine } = usePlace();
  const run = useRun();
  const { act } = useAct();
  const doctor = useCommand('doctor.run');
  const config = useCommand('config.get');
  useEvery(config.refresh, CONFIG_EVERY_MS);
  const company = companyOf(config.data);
  // With no profile yet nothing else says whether a company manages this Mac.
  const needsProfileSetup = config.error?.code === 'not_found';
  const signIn = useSignIn(needsProfileSetup || !!company?.sets('signIn.provider'), sessions);
  const prompts = useCommand('prompts.list');
  const projects = useCommand('projects.list');
  useNewProjects(projects.data, sessions, projects.refresh);
  const prs = usePrs();
  const project =
    view.kind === 'project' ? projects.data?.find((p) => p.name === view.name) : undefined;
  const sorted = useSortedProjects(
    projects.data,
    sessions,
    view.kind === 'project' ? view.name : undefined,
    config.data?.projects?.sort,
  );
  const { ready, onboarding, onSessionsLoaded } = useInitialView({
    config: config.data,
    needsProfileSetup,
    projects: projects.data,
    sessions,
    failed: (!!config.error && !needsProfileSetup) || !!projects.error,
    setView,
  });
  // The one-time offers are the Mac's: on a machine they would open over its setup.
  const settled = ready && !onboarding && !machine && !!projects.data?.length;
  const tour = useBotsTour({
    bots,
    config: config.data,
    allowed: settled && !overlay && !bots.off,
    onSaved: () => void config.refresh(),
  });
  const showBack = useCallback(
    (next: ReadonlyMap<string, string>) =>
      setView((current) => {
        const id = current.kind === 'session' && next.get(current.id);
        return id ? { kind: 'session', id } : current;
      }),
    [setView],
  );
  const restore = useRestoreSessions(ready && !onboarding && !!config.data, sessions, showBack);
  useDiscoveryOffer({
    config: config.data,
    projects: projects.data,
    // A machine's own setup asks for its first project.
    settingUp: onboarding || !!machine,
    offer: () => dialogs.addProject({ kind: 'discover', returnFocus: null }),
  });
  const profileInitialised = async () => {
    await Promise.all([config.refresh(), doctor.refresh(), prompts.refresh(), projects.refresh()]);
  };
  const startOnboarding = () =>
    void act(async () => {
      // Onboarding's fields only, by path: discovery keeps its state.
      if (!(await run('config.set', { path: 'onboarding.step', value: 0 }))) return undefined;
      if (!(await run('config.set', { path: 'onboarding.status', value: 'active' })))
        return undefined;
      await config.refresh();
      navigate({ kind: 'onboarding' });
      return undefined;
    });
  const sidebarProjects = sorted.sorted ?? projects.data ?? [];
  // The sidebar's read: the sorted one once the sort is known, else the plain list.
  const reorderSessions = useReorderSessions(sorted.sorted ? sorted.read : projects);
  /** A project unregistered while in view gives way to its nearest neighbour in the sidebar. */
  const projectUnregistered = (name: string) => {
    void projects.refresh();
    if (view.kind !== 'project' || view.name !== name) return;
    const next = nearestProject(sidebarGroups(sidebarProjects, sessions).visible, name);
    navigate(next ? { kind: 'project', name: next.name } : { kind: 'sessions' });
  };
  const quit = useCloseGuard(config.data, workspace.askFirst);
  useVisualAlert(config.data, sessions);
  useAppearance(config.data?.appearance);
  const shortcuts = config.data?.shortcuts ?? DEFAULT_SHORTCUTS;
  const canStart =
    !unusable(config.error) &&
    !signIn.locked &&
    live &&
    (projects.data?.some((entry) => entry.exists) ?? false);
  const { starting, requestNewSession } = useStartSession({
    view,
    sessions,
    projects: projects.data,
    navigate,
    navigateLatest,
  });
  const { planLimits, awake } = useBackgroundWork({
    config: config.data,
    projects: projects.data,
    sessions,
    view,
    sends: !signIn.locked,
    navigateLatest,
  });
  const linkGuidance = useMesaLinks({
    session: (id) => navigateLatest({ kind: 'session', id }),
    file: ({ project, checkout, path, line }) =>
      navigateLatest({
        kind: 'project',
        name: project,
        tab: 'files',
        file: { checkout, path, line },
      }),
    bot: (to) =>
      'view' in to
        ? navigateLatest(to.view)
        : bots.openDialog({ kind: 'settings', id: to.settings }),
    clone: dialogs.openClone,
    share: dialogs.openShare,
    library: dialogs.openInvitation,
    profileChanged: () => {
      dialogs.closeInvitation();
      dialogs.closeShare();
      setView((current) => (current.kind === 'session' ? { kind: 'sessions' } : current));
    },
  });
  useNativeNotifications(navigateLatest);
  usePhonePush();
  usePhoneListenerOnLaunch();
  const unread = useUnread(view, sessions);
  useExternalLinks();
  useExternalLinks(studio.side?.document ?? null);
  useGlobalShortcuts({
    shortcuts,
    onSearch: () => search.toggleSearch('all'),
    onSwitchSession: () => search.toggleSearch('sessions'),
    onKeyboardShortcuts: () => {
      search.closeSearch();
      setOverlay('shortcuts');
    },
    onBoard: () => navigate({ kind: 'sessions' }),
    onNewSession: () => {
      if (canStart) requestNewSession();
    },
    onToggleUnread: unread.toggleShown,
  });
  useBotKeys(bots, view.kind === 'session' ? view.id : undefined);
  const choose = usePaletteChoice({
    view,
    navigate,
    act,
    prompts: prompts.data,
    requests,
    bots,
    openSettings: workspace.openSettings,
    onNewSession: () => void requestNewSession(),
    profileMenu,
  });
  return {
    studio,
    workspace,
    search,
    requests,
    dialogs,
    sessions,
    setSessions,
    onSessionsLoaded,
    bots,
    tour,
    signIn,
    prs,
    unread,
    config,
    doctor,
    prompts,
    projects,
    /** The project in view, when it is listed. */
    project,
    company,
    needsProfileSetup,
    ready,
    settled,
    sorted,
    sidebarProjects,
    reorderSessions,
    projectUnregistered,
    restore,
    profileInitialised,
    startOnboarding,
    /** Reads again what a company's settings change. */
    checkAgain: () => void Promise.all([config.refresh(), doctor.refresh(), projects.refresh()]),
    saveSetting: (path: string, value: unknown) =>
      void run('config.set', { path, value }).then((saved) => saved && config.refresh()),
    canStart,
    starting,
    requestNewSession,
    /** Starts one in `project`, General included. */
    newSessionIn: (project: string, location?: SessionLocation, parent?: string) =>
      requestNewSession({
        ...(project === GENERAL_PROJECT ? { general: true } : { project }),
        location,
        parent,
      }),
    shortcuts,
    planLimits,
    awake,
    linkGuidance,
    choose,
    profileMenu,
    quit,
  };
}

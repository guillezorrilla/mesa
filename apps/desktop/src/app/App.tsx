import type { TreeRow } from '@mesa/core';
import { DEFAULT_SHORTCUTS, GENERAL_PROJECT, type SidebarTabId } from '@mesa/core/browser';
import { useCallback, useRef, useState } from 'react';
import { useToast, warningOf } from '@/components/status/Toast';
import { BotDialogs } from '@/features/bots/BotDialogs';
import { BotsTourDialog } from '@/features/bots/tour/BotsTourDialog';
import { TourReturn } from '@/features/bots/tour/TourReturn';
import { BotsTourContext, useBotsTour } from '@/features/bots/tour/useBotsTour';
import { BotsContext, useBots } from '@/features/bots/useBots';
import { GuideBar } from '@/features/company/guide/GuideBar';
import { CompanyWelcome } from '@/features/company/welcome/CompanyWelcome';
import { UnsavedFilesDialog } from '@/features/files/UnsavedFilesDialog';
import { JoinLibraryDialog } from '@/features/library/joining/JoinLibraryDialog';
import { useLibraryTaking } from '@/features/library/useLibraryTaking';
import { MachineBar } from '@/features/machines/MachineBar';
import { useNativeNotifications } from '@/features/notifications/useNativeNotifications';
import { useVisualAlert } from '@/features/notifications/useVisualAlert';
import { companyOf, unusable } from '@/features/organization/company';
import { ManagedBar } from '@/features/organization/ManagedBar';
import { SignInBar } from '@/features/organization/SignInBar';
import { SignInContext, useSignIn } from '@/features/organization/useSignIn';
import { usePhoneListenerOnLaunch } from '@/features/phone/usePhoneListenerOnLaunch';
import { usePhonePush } from '@/features/phone/usePhonePush';
import type { ProjectAddRequest } from '@/features/projects/add/AddProjectMenu';
import { CloneProjectDialog } from '@/features/projects/add/CloneProjectDialog';
import { ProjectAddDialog } from '@/features/projects/add/ProjectAddDialog';
import { useDiscoveryOffer } from '@/features/projects/discovery/useDiscoveryOffer';
import { nearestProject } from '@/features/projects/sidebar/nearestProject';
import { useSortedProjects } from '@/features/projects/sidebar/useSortedProjects';
import { PrsContext, usePrs } from '@/features/prs/usePrs';
import { CommandPalette } from '@/features/search/CommandPalette';
import { useSearchPalette } from '@/features/search/useSearchPalette';
import { useKeepAwake } from '@/features/sessions/awake/useKeepAwake';
import { useRestoreSessions } from '@/features/sessions/awake/useRestoreSessions';
import { useSleepIdle } from '@/features/sessions/awake/useSleepIdle';
import { SharedSessionDialog } from '@/features/sessions/share/opening/SharedSessionDialog';
import { sidebarGroups } from '@/features/sessions/sidebar/sidebarGroups';
import { useReorderSessions } from '@/features/sessions/sidebar/useReorderSessions';
import { useStartSession } from '@/features/sessions/start/useStartSession';
import { type IdleDeliveryCommand, useIdleDelivery } from '@/features/sessions/useIdleDelivery';
import { UnreadContext, useUnread } from '@/features/sessions/useUnread';
import { OpenSettingsContext } from '@/features/settings/useOpenSettings';
import { useSidebarTabs } from '@/features/sidebar/useSidebarTabs';
import { usePlanLimits } from '@/features/usage/limits/usePlanLimits';
import { useCostAlerts } from '@/features/usage/spend/useCostAlerts';
import { useUsagePolling } from '@/features/usage/useUsagePolling';
import { AddVaultProvider } from '@/features/vault/obsidian/AddVaultProvider';
import { useOpenInObsidian } from '@/features/vault/obsidian/useOpenInObsidian';
import { cleanupIsOn, useCleanupPass } from '@/features/worktrees/cleanup/useCleanupPass';
import { openWorktrees, useWorktreeVisits } from '@/features/worktrees/cleanup/useWorktreeVisits';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { LiveActions } from '@/lib/place/LiveActions';
import { usePlace } from '@/lib/place/usePlace';
import { useEvery } from '@/lib/time/useEvery';
import { NavigateContext } from '@/lib/window/useNavigate';
import { LoadingScreen } from './LoadingScreen';
import { paletteView } from './navigation/navigation';
import { useExternalLinks } from './navigation/useExternalLinks';
import { useInitialView } from './navigation/useInitialView';
import { useMesaLinks } from './navigation/useMesaLinks';
import { useWorkspaceNavigation } from './navigation/useWorkspaceNavigation';
import { QuitDialog } from './QuitDialog';
import { StatusBar } from './StatusBar';
import { WorkspaceSidebar } from './sidebar/WorkspaceSidebar';
import { TitleBar } from './TitleBar';
import { useAppearance } from './useAppearance';
import { useAppMenu } from './useAppMenu';
import { useCloseGuard } from './useCloseGuard';
import { useGlobalShortcuts } from './useGlobalShortcuts';
import { useNewProjects } from './useNewProjects';
import { type SessionRequest, WorkspaceMain } from './WorkspaceMain';
import { WorkspaceOverlays } from './WorkspaceOverlays';

/** How often the app reads the plan limits, which also raises their Inbox notice. */
const PLAN_LIMITS_EVERY_MS = 120_000;
/** How often the settings are read again, so one the company changes or breaks shows. */
const CONFIG_EVERY_MS = 60_000;

/** The app, with the add-vault guide around it, so the palette's Open vault has it too. */
export function App() {
  return (
    <AddVaultProvider>
      <AppShell />
    </AddVaultProvider>
  );
}

function AppShell() {
  const workspace = useWorkspaceNavigation();
  const { view, setView, navigate, navigateLatest, overlay, setOverlay } = workspace;
  // The company guide fills the window, so nothing else is beside it.
  const guiding = view.kind === 'company';
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [sessions, setSessions] = useState<TreeRow[]>([]);
  const bots = useBots({ sessions, navigateLatest });
  const search = useSearchPalette();
  const [archiveSessionRequest, setArchiveSessionRequest] = useState<SessionRequest>();
  const [dependencySessionRequest, setDependencySessionRequest] = useState<SessionRequest>();
  const [shareSessionRequest, setShareSessionRequest] = useState<SessionRequest>();
  const [promptInsertRequest, setPromptInsertRequest] = useState<{
    session: string;
    text: string;
  }>();
  const [cloneLink, setCloneLink] = useState<{ url: string; request: number }>();
  /** The share a new session starts from: its link, empty until pasted. */
  const [shareLink, setShareLink] = useState<string>();
  /** The company library a link invites to. */
  const [invitation, setInvitation] = useState<string>();
  const [projectAdd, setProjectAdd] = useState<ProjectAddRequest>();
  const [openTab, setOpenTab] = useState<{ tab: SidebarTabId; at: number }>();
  const openSidebarTab = (tab: SidebarTabId) => setOpenTab({ tab, at: Date.now() });
  const profileMenu = useRef<HTMLDetailsElement>(null);
  const { live, machine } = usePlace();
  const run = useRun();
  const toast = useToast();
  const { openVault } = useOpenInObsidian();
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
  const tabBar = useSidebarTabs();
  // A hidden tab's count reaches the Inbox instead.
  const hiddenCounts = tabBar.tabs
    .filter((tab) => !tab.shown && tab.id === 'reviews' && prs.toAct > 0)
    .map((tab) => ({ id: tab.id, label: tab.label, count: prs.toAct }));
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
    offer: () => setProjectAdd({ kind: 'discover', returnFocus: null }),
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
  const closeProjectAdd = () => setProjectAdd(undefined);
  const projectRegistered = async () => {
    await projects.refresh();
  };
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
  const shareSession = (id: string) => {
    navigate({ kind: 'session', id });
    setShareSessionRequest((request) => ({ count: (request?.count ?? 0) + 1, ids: [id] }));
  };
  const quit = useCloseGuard(config.data);
  const waiting = useVisualAlert(config.data, sessions);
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
  useCostAlerts(navigateLatest);
  // Read with the bar hidden too, so a limit at its warning percent still reaches the Inbox.
  const planLimits = usePlanLimits(PLAN_LIMITS_EVERY_MS);
  useUsagePolling(planLimits.reload);
  useLibraryTaking();
  const delivery: IdleDeliveryCommand[] = [];
  // Nothing is sent to a session meanwhile, so what waits is kept.
  const sends = !signIn.locked;
  if (sends && config.data?.sessions?.prEvents) delivery.push('prEvents.deliver');
  if (sends && config.data?.sessions?.childReports) delivery.push('reports.deliver');
  if (sends && config.data?.sessions?.continueAfterLimit) delivery.push('sessions.continueLimited');
  useIdleDelivery(delivery, sessions);
  const awake = useKeepAwake(config.data?.sessions?.keepAwake, sessions);
  useSleepIdle(
    view,
    config.data?.sessions?.sleepAfterMinutes,
    config.data?.sessions?.workerSleepMinutes,
  );
  useCleanupPass(cleanupIsOn(config.data, projects.data));
  useWorktreeVisits(openWorktrees(view, sessions));
  const linkGuidance = useMesaLinks({
    session: (id) => navigateLatest({ kind: 'session', id }),
    clone: (url) => {
      setCloneLink((last) => ({ url, request: (last?.request ?? 0) + 1 }));
    },
    // One share at a time: a web page must not swap the share under the person's click.
    share: (link) => {
      if (shareLink === undefined) setShareLink((open) => open ?? link);
      else toast('Close the share that is open, then open the link again.');
    },
    library: (link) => {
      if (invitation === undefined) setInvitation((open) => open ?? link);
      else toast('Close the invitation that is open, then open the link again.');
    },
    profileChanged: () => {
      setInvitation(undefined);
      setShareLink(undefined);
      setView((current) => (current.kind === 'session' ? { kind: 'sessions' } : current));
    },
  });
  useNativeNotifications(navigateLatest);
  usePhonePush();
  usePhoneListenerOnLaunch();
  const unread = useUnread(view, sessions);
  useAppMenu(navigateLatest);
  useExternalLinks();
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
  return (
    <SignInContext value={signIn}>
      <OpenSettingsContext value={workspace.openSettings}>
        <BotsContext value={bots}>
          <BotsTourContext value={tour}>
            {!ready && <LoadingScreen />}
            {/* Mounted while loading, so the session tree it reads loads behind the loading screen. */}
            {/* Fixed to the window: a focus or a wheel that scrolls the document cannot move the shell. */}
            <div
              hidden={!ready}
              className="fixed inset-0 flex min-h-[480px] flex-col overflow-hidden"
            >
              {guiding && <GuideBar onClose={workspace.closeGuide} />}
              {/* Out of sight and not unmounted, so what is open there stays. */}
              <div className="contents" hidden={guiding}>
                <TitleBar
                  view={view}
                  navigate={navigate}
                  overlay={overlay}
                  onOverlay={setOverlay}
                  onSettings={workspace.openSettings}
                  searchShortcut={shortcuts.search}
                  onSearch={() => search.openSearch()}
                  projects={projects.data}
                  currentProject={project?.name}
                  canStart={canStart}
                  onNewSession={requestNewSession}
                  onFromShare={() => setShareLink('')}
                  doctor={doctor.data}
                  onRecheck={doctor.refresh}
                  profileMenu={profileMenu}
                  awake={awake}
                  hiddenCounts={hiddenCounts}
                  onTab={openSidebarTab}
                />
              </div>
              <MachineBar />
              <ManagedBar
                error={config.error}
                busy={config.busy}
                onCheck={() =>
                  void Promise.all([config.refresh(), doctor.refresh(), projects.refresh()])
                }
              />
              <SignInBar signIn={signIn} company={company} />
              {linkGuidance && (
                <p role="status" data-testid="mesa-link-guidance" className="px-6 py-2 text-sm">
                  {linkGuidance}
                </p>
              )}
              <PrsContext value={prs}>
                <div className="flex min-h-0 flex-1">
                  <UnreadContext value={unread}>
                    <div className="contents" hidden={guiding}>
                      <WorkspaceSidebar
                        view={view}
                        onView={navigate}
                        projects={sidebarProjects}
                        sort={sorted.sort}
                        onSort={sorted.setSort}
                        sessions={sessions}
                        waiting={waiting}
                        collapsed={sidebarCollapsed}
                        onCollapse={() => setSidebarCollapsed((value) => !value)}
                        onAddProject={setProjectAdd}
                        onProjectsChanged={() => void projects.refresh()}
                        onReorderSessions={reorderSessions}
                        onProjectUnregistered={projectUnregistered}
                        starting={starting}
                        lastSession={workspace.lastSession}
                        lastProject={workspace.lastProject}
                        lastPr={workspace.lastPr}
                        tabBar={tabBar}
                        openTab={openTab}
                        onNewSession={(project, location, parent) =>
                          requestNewSession({
                            ...(project === GENERAL_PROJECT ? { general: true } : { project }),
                            location,
                            parent,
                          })
                        }
                        onArchiveSession={(id) => {
                          navigate({ kind: 'session', id });
                          setArchiveSessionRequest((request) => ({
                            count: (request?.count ?? 0) + 1,
                            ids: [id],
                          }));
                        }}
                        onRestoreAll={restore.restoreAll}
                        restoring={restore.restoring}
                        onArchiveSessions={(ids) =>
                          setArchiveSessionRequest((request) => ({
                            count: (request?.count ?? 0) + 1,
                            ids,
                          }))
                        }
                        onShareSession={shareSession}
                        onDependencySession={(id) => {
                          navigate({ kind: 'session', id });
                          setDependencySessionRequest((request) => ({
                            count: (request?.count ?? 0) + 1,
                            ids: [id],
                          }));
                        }}
                      />
                    </div>
                  </UnreadContext>
                  <NavigateContext value={navigate}>
                    {/* What was read stays to read while a machine is away; its actions are off. */}
                    <LiveActions>
                      <WorkspaceMain
                        view={view}
                        project={project}
                        navigate={navigate}
                        config={config}
                        projects={projects}
                        needsProfileSetup={needsProfileSetup}
                        onProfileInitialised={profileInitialised}
                        prompts={prompts}
                        doctor={doctor}
                        sessions={sessions}
                        onRowsChange={setSessions}
                        onSessionsLoaded={onSessionsLoaded}
                        filesDirty={workspace.filesDirty}
                        onFilesDirtyChange={workspace.setFilesDirty}
                        prTabs={workspace.prTabs}
                        onPrTab={workspace.setPrTab}
                        onNewSession={requestNewSession}
                        onAddProject={setProjectAdd}
                        onProjectUnregistered={projectUnregistered}
                        onCloseGuide={workspace.closeGuide}
                        onVaultSettings={() => workspace.openSettings('general')}
                        archiveSessionRequest={archiveSessionRequest}
                        dependencySessionRequest={dependencySessionRequest}
                        shareSessionRequest={shareSessionRequest}
                        promptInsertRequest={promptInsertRequest}
                      />
                    </LiveActions>
                  </NavigateContext>
                </div>
              </PrsContext>
              {!guiding && config.data?.appearance?.statusBar && (
                <StatusBar
                  limits={planLimits}
                  appearance={config.data.appearance}
                  onSave={(path, value) =>
                    void run('config.set', { path, value }).then(
                      (saved) => saved && config.refresh(),
                    )
                  }
                  onUsage={() => navigateLatest({ kind: 'usage' })}
                />
              )}
              <CommandPalette
                mode={search.mode}
                onMode={search.openSearch}
                onClose={search.closeSearch}
                projects={projects.data ?? []}
                sessions={sessions}
                prompts={view.kind === 'session' ? prompts.data : undefined}
                canShare={view.kind === 'session'}
                shortcuts={shortcuts}
                returnFocus={search.returnFocus.current}
                onSelect={(hit) => {
                  const target = paletteView(hit);
                  if (hit.kind === 'prompt' && view.kind === 'session') {
                    const saved = prompts.data?.find((prompt) => prompt.name === hit.id);
                    if (saved) setPromptInsertRequest({ session: view.id, text: saved.text });
                  } else if (target) navigate(target);
                  else if (hit.id === 'new-session') requestNewSession();
                  else if (hit.id === 'share-session') {
                    if (view.kind === 'session') shareSession(view.id);
                  } else if (hit.id === 'new-bot') bots.openDialog({ kind: 'new' });
                  else if (hit.id === 'reviews') openSidebarTab('reviews');
                  else if (hit.id === 'smarter-decisions') workspace.openSettings('decisions');
                  else if (hit.id === 'open-vault') {
                    void act(async () => warningOf(await openVault()));
                  } else if (hit.id === 'profile') {
                    if (profileMenu.current) profileMenu.current.open = true;
                    profileMenu.current?.querySelector('summary')?.focus();
                  }
                }}
              />
              <WorkspaceOverlays
                overlay={overlay}
                onOverlay={setOverlay}
                settingsCategory={workspace.settingsCategory}
                config={config}
                doctor={doctor}
                onProjectsChanged={() => void projects.refresh()}
                navigate={navigate}
                screen={view.kind}
                onReplayTour={startOnboarding}
                offerPhoneBeta={settled && !tour.busy}
                openSettings={workspace.openSettings}
              />
              {ready && (company || needsProfileSetup) ? (
                <CompanyWelcome onChanged={profileInitialised}>
                  <BotsTourDialog />
                </CompanyWelcome>
              ) : (
                <BotsTourDialog />
              )}
              <TourReturn />
              <BotDialogs projects={projects.data} project={project?.name} />
              {cloneLink && (
                <CloneProjectDialog
                  key={cloneLink.request}
                  url={cloneLink.url}
                  onCancel={() => setCloneLink(undefined)}
                  onCloned={async (name) => {
                    await projects.refresh();
                    navigate({ kind: 'project', name });
                  }}
                />
              )}
              {shareLink !== undefined && (
                <SharedSessionDialog
                  link={shareLink}
                  projects={projects.data}
                  onCloned={projects.refresh}
                  onCancel={() => setShareLink(undefined)}
                  onOpened={(id) => {
                    setShareLink(undefined);
                    navigateLatest({ kind: 'session', id });
                  }}
                />
              )}
              {invitation !== undefined && (
                <JoinLibraryDialog
                  invitation={invitation}
                  onCancel={() => setInvitation(undefined)}
                  onJoined={() => setInvitation(undefined)}
                />
              )}
              {projectAdd && (
                <ProjectAddDialog
                  request={projectAdd}
                  onCancel={closeProjectAdd}
                  onRegistered={projectRegistered}
                />
              )}
              {workspace.leaving && (
                <UnsavedFilesDialog
                  onDiscard={workspace.discardPending}
                  onCancel={workspace.cancelPending}
                />
              )}
              {quit.quitOpen && (
                <QuitDialog
                  closing={quit.closing}
                  onQuit={quit.confirmQuit}
                  onCancel={quit.cancelQuit}
                />
              )}
            </div>
          </BotsTourContext>
        </BotsContext>
      </OpenSettingsContext>
    </SignInContext>
  );
}

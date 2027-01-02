import { useState } from 'react';
import { BotDialogs } from '@/features/bots/dialogs/BotDialogs';
import { BotsTourDialog } from '@/features/bots/tour/BotsTourDialog';
import { TourReturn } from '@/features/bots/tour/TourReturn';
import { BotsTourContext } from '@/features/bots/tour/useBotsTour';
import { BotsContext } from '@/features/bots/useBots';
import { GuideBar } from '@/features/company/guide/GuideBar';
import { CompanyWelcome } from '@/features/company/welcome/CompanyWelcome';
import { CodeColours } from '@/features/files/editor/monaco/CodeColours';
import { FileTabsRoot } from '@/features/files/tabs/useFileTabs';
import { UnsavedFilesDialog } from '@/features/files/UnsavedFilesDialog';
import { MachineBar } from '@/features/machines/MachineBar';
import { ManagedBar } from '@/features/organization/ManagedBar';
import { SignInBar } from '@/features/organization/SignInBar';
import { SignInContext } from '@/features/organization/useSignIn';
import { PrsContext } from '@/features/prs/usePrs';
import { CommandPalette } from '@/features/search/CommandPalette';
import { UnreadContext } from '@/features/sessions/useUnread';
import { OpenSettingsContext } from '@/features/settings/useOpenSettings';
import { AddVaultProvider } from '@/features/vault/obsidian/AddVaultProvider';
import { LiveActions } from '@/lib/place/LiveActions';
import { NavigateContext } from '@/lib/window/useNavigate';
import { LoadingScreen } from './LoadingScreen';
import { QuitDialog } from './QuitDialog';
import { StatusBar } from './StatusBar';
import { filesInView } from './shell/filesInView';
import { useAppShell } from './shell/useAppShell';
import { WorkspaceDialogs } from './shell/WorkspaceDialogs';
import { WorkspaceSidebar } from './sidebar/WorkspaceSidebar';
import { TitleBar } from './TitleBar';
import { WorkspaceMain } from './WorkspaceMain';
import { WorkspaceOverlays } from './WorkspaceOverlays';

/** The app, with the add-vault guide around it, so the palette's Open vault has it too, and the colours of code. */
export function App() {
  return (
    <AddVaultProvider>
      <CodeColours>
        <AppShell />
      </CodeColours>
    </AddVaultProvider>
  );
}

/** Draws the window: the bars, the sidebar, the main pane and what opens over them. */
function AppShell() {
  const shell = useAppShell();
  const { workspace, search, requests, dialogs, restore, sorted, quit } = shell;
  const { config, doctor, prompts, projects, project, company, needsProfileSetup } = shell;
  const { sessions, bots, tour, signIn, prs, unread, planLimits, shortcuts } = shell;
  const { ready, settled, canStart, requestNewSession } = shell;
  const { view, navigate, navigateLatest, overlay, setOverlay } = workspace;
  // The company guide fills the window, so nothing else is beside it.
  const guiding = view.kind === 'company';
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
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
                  projects={projects.data}
                  currentProject={project?.name}
                  canStart={canStart}
                  onNewSession={requestNewSession}
                  onFromShare={dialogs.startFromShare}
                  doctor={doctor.data}
                  onRecheck={doctor.refresh}
                  profileMenu={shell.profileMenu}
                  awake={shell.awake}
                />
              </div>
              <MachineBar />
              <ManagedBar error={config.error} busy={config.busy} onCheck={shell.checkAgain} />
              <SignInBar signIn={signIn} company={company} />
              {shell.linkGuidance && (
                <p role="status" data-testid="mesa-link-guidance" className="px-6 py-2 text-sm">
                  {shell.linkGuidance}
                </p>
              )}
              <PrsContext value={prs}>
                <NavigateContext value={navigateLatest}>
                  <div className="flex min-h-0 flex-1">
                    <UnreadContext value={unread}>
                      <div className="contents" hidden={guiding}>
                        <WorkspaceSidebar
                          view={view}
                          onView={navigate}
                          projects={shell.sidebarProjects}
                          sort={sorted.sort}
                          onSort={sorted.setSort}
                          sessions={sessions}
                          collapsed={sidebarCollapsed}
                          onCollapse={() => setSidebarCollapsed((value) => !value)}
                          searchShortcut={shortcuts.search}
                          onSearch={() => search.openSearch()}
                          onAddProject={dialogs.addProject}
                          onProjectsChanged={() => void projects.refresh()}
                          onReorderSessions={shell.reorderSessions}
                          onProjectUnregistered={shell.projectUnregistered}
                          starting={shell.starting}
                          reviews={workspace.reviews}
                          onNewSession={shell.newSessionIn}
                          onArchiveSession={requests.archiveSession}
                          onRestoreAll={restore.restoreAll}
                          restoring={restore.restoring}
                          onArchiveSessions={requests.archiveSessions}
                          onShareSession={requests.shareSession}
                          onDependencySession={requests.dependencySession}
                        />
                      </div>
                    </UnreadContext>
                    {/* What was read stays to read while a machine is away; its actions are off. */}
                    <LiveActions>
                      <FileTabsRoot onUnsaved={workspace.setUnsaved}>
                        <WorkspaceMain
                          view={view}
                          project={project}
                          navigate={navigate}
                          config={config}
                          projects={projects}
                          needsProfileSetup={needsProfileSetup}
                          onProfileInitialised={shell.profileInitialised}
                          prompts={prompts}
                          doctor={doctor}
                          sessions={sessions}
                          onRowsChange={shell.setSessions}
                          onSessionsLoaded={shell.onSessionsLoaded}
                          studio={shell.studio}
                          sharedRequest={dialogs.sharedRequest}
                          onApiDirtyChange={workspace.setApiDirty}
                          onFilesDirtyChange={workspace.setFilesDirty}
                          reviews={workspace.reviews}
                          reviewsProject={workspace.reviewsProject}
                          onReviewsProject={workspace.setReviewsProject}
                          onNewSession={requestNewSession}
                          onAddProject={dialogs.addProject}
                          onProjectUnregistered={shell.projectUnregistered}
                          onCloseGuide={workspace.closeGuide}
                          onVaultSettings={() => workspace.openSettings('general')}
                          {...requests.asked}
                        />
                      </FileTabsRoot>
                    </LiveActions>
                  </div>
                </NavigateContext>
              </PrsContext>
              {!guiding && config.data?.appearance?.statusBar && (
                <StatusBar
                  limits={planLimits}
                  appearance={config.data.appearance}
                  onSave={shell.saveSetting}
                  onUsage={() => navigateLatest({ kind: 'usage' })}
                />
              )}
              <CommandPalette
                mode={search.mode}
                onMode={search.openSearch}
                onClose={search.closeSearch}
                projects={projects.data ?? []}
                bots={bots.bots}
                sessions={sessions}
                prompts={view.kind === 'session' ? prompts.data : undefined}
                canShare={view.kind === 'session'}
                files={filesInView(view, sessions)}
                onFile={(open) => requests.askFile({ open })}
                shortcuts={shortcuts}
                returnFocus={search.returnFocus}
                onSelect={shell.choose}
              />
              <WorkspaceOverlays
                overlay={overlay}
                onOverlay={setOverlay}
                settings={workspace.settings}
                config={config}
                doctor={doctor}
                onProjectsChanged={() => void projects.refresh()}
                navigate={navigate}
                screen={view.kind}
                onReplayTour={shell.startOnboarding}
                offerPhoneBeta={settled && !tour.busy}
                openSettings={workspace.openSettings}
              />
              {ready && (company || needsProfileSetup) ? (
                <CompanyWelcome onChanged={shell.profileInitialised}>
                  <BotsTourDialog />
                </CompanyWelcome>
              ) : (
                <BotsTourDialog />
              )}
              <TourReturn />
              <BotDialogs
                projects={projects.data}
                project={project?.name}
                session={view.kind === 'session' ? view.id : undefined}
              />
              <WorkspaceDialogs
                dialogs={dialogs}
                projects={projects}
                navigate={navigate}
                navigateLatest={navigateLatest}
              />
              {workspace.leaving && (
                <UnsavedFilesDialog
                  onDiscard={workspace.discardPending}
                  onCancel={workspace.cancelPending}
                />
              )}
              {quit.quitOpen && (
                <QuitDialog
                  backup={quit.backup}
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

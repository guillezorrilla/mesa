import type { Config, DoctorReport, ProjectRow, SavedPrompt, TreeRow } from '@mesa/core';
import { useState } from 'react';
import { KeptScreen } from '@/components/layout/KeptScreen';
import { SideWindow } from '@/components/layout/SideWindow';
import { useToast } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { ApiStudioScreen } from '@/features/api/ApiStudioScreen';
import type { SharedRequest } from '@/features/api/ImportDialog';
import { OpenSessionDraft, type SessionDraft } from '@/features/api/sessionDraft';
import type { StudioWindow } from '@/features/api/window/useStudioWindow';
import { AutomationsScreen } from '@/features/automations/AutomationsScreen';
import { BackupScreen } from '@/features/backup/BackupScreen';
import { GroupScreen } from '@/features/bots/groups/GroupScreen';
import { NeedsYouScreen } from '@/features/bots/needs/NeedsYouScreen';
import { CompanyGuideScreen } from '@/features/company/guide/CompanyGuideScreen';
import { DoctorScreen } from '@/features/doctor/DoctorScreen';
import type { FileRequest } from '@/features/files/quick/useQuickOpen';
import { HelpScreen } from '@/features/help/HelpScreen';
import { HooksUpdateCard } from '@/features/hooks/HooksUpdateCard';
import { ImpactScreen } from '@/features/impact/ImpactScreen';
import { CloudLogsKeptScreen } from '@/features/logs/cloud/CloudLogsKeptScreen';
import { MachineNotSetUp } from '@/features/machines/MachineNotSetUp';
import { OfficeScreen } from '@/features/office/OfficeScreen';
import { OnboardingScreen } from '@/features/onboarding/OnboardingScreen';
import { namesSessions } from '@/features/organization/company';
import type { ProjectAddRequest } from '@/features/projects/add/AddProjectMenu';
import { ProjectScreen } from '@/features/projects/ProjectScreen';
import { SavedPromptsScreen } from '@/features/prompts/SavedPromptsScreen';
import { prKey } from '@/features/prs/prKey';
import { PrScreen } from '@/features/prs/pullRequest/PrScreen';
import { ReviewsScreen } from '@/features/prs/ReviewsScreen';
import { PrSetupScreen } from '@/features/prs/setup/PrSetupScreen';
import { SessionsScreen } from '@/features/sessions/SessionsScreen';
import type { SessionPreset } from '@/features/sessions/start/useStartSession';
import { SmarterDecisionsTip } from '@/features/settings/decisions/SmarterDecisionsTip';
import { TasksScreen } from '@/features/tasks/TasksScreen';
import { SourceReviewNotice } from '@/features/vault/upkeep/SourceReviewNotice';
import { VaultScreen } from '@/features/vault/VaultScreen';
import { CommandScope, type CommandState } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';
import { cn } from '@/lib/utils';
import {
  isReviews,
  type ProjectTab,
  type ReviewsView,
  type WorkspaceView,
} from '@/lib/window/workspaceView';

/** A sidebar request the Sessions screen acts on once per new `count`. */
export type SessionRequest = { count: number; ids: string[] };

/** The main pane: the screen for the view. */
export function WorkspaceMain(props: {
  view: WorkspaceView;
  /** The project in view, when it is listed. */
  project?: ProjectRow;
  navigate: (view: WorkspaceView) => void;
  config: CommandState<Config>;
  projects: CommandState<ProjectRow[]>;
  needsProfileSetup: boolean;
  onProfileInitialised: () => Promise<void>;
  prompts: CommandState<SavedPrompt[]>;
  doctor: CommandState<DoctorReport>;
  sessions: readonly TreeRow[];
  onRowsChange: (rows: TreeRow[]) => void;
  onSessionsLoaded: () => void;
  studio: StudioWindow;
  sharedRequest?: SharedRequest;
  onApiDirtyChange: (dirty: boolean) => void;
  onFilesDirtyChange: (dirty: boolean) => void;
  /** Where Reviews is or was left; none before its first visit. */
  reviews?: ReviewsView;
  /** The project Reviews is narrowed to, empty for all. */
  reviewsProject: string;
  onReviewsProject: (project: string) => void;
  onNewSession: (preset: SessionPreset) => void;
  onAddProject: (request: ProjectAddRequest) => void;
  onProjectUnregistered: (name: string) => void;
  onVaultSettings: () => void;
  onCloseGuide: () => void;
  archiveSessionRequest?: SessionRequest;
  dependencySessionRequest?: SessionRequest;
  shareSessionRequest?: SessionRequest;
  promptInsertRequest?: { session: string; text: string };
  fileRequest?: FileRequest;
}) {
  const { view, reviews, project, navigate, config, projects, prompts, needsProfileSetup, studio } =
    props;
  const studioShown = view.kind === 'api' || !!studio.side;
  // Where API Studio's links go: here, in front of its own window.
  const fromStudio = (next: WorkspaceView) => {
    navigate(next);
    if (studio.side) studio.focusMain();
  };
  const toast = useToast();
  const [apiDraft, setApiDraft] = useState<SessionDraft>();
  // Each project's tab, so going back to one keeps it.
  const [projectTabs, setProjectTabs] = useState<Record<string, ProjectTab>>({});
  const { machine } = usePlace();
  // A machine has a setup of its own, so it gets the first run only when it is asked for again.
  const unready = config.data?.onboarding?.status !== 'active' && machine;
  const sessionView = view.kind === 'session';
  const startView = view.kind === 'sessions';
  // Logs, Reviews and Tasks fill the area; their panes scroll on their own.
  const logsView = view.kind === 'logs';
  return (
    <main
      className={
        sessionView ||
        view.kind === 'api' ||
        isReviews(view) ||
        view.kind === 'tasks' ||
        view.kind === 'bot-group'
          ? 'min-w-0 flex-1 overflow-hidden'
          : logsView
            ? 'flex min-w-0 flex-1 overflow-hidden'
            : cn('min-w-0 flex-1 overflow-auto px-6 py-5', startView && 'flex flex-col gap-4')
      }
    >
      {startView && (
        <>
          <HooksUpdateCard />
          {config.data?.vault && !needsProfileSetup && !unready && (
            <CommandScope value={config.data.vault} key={config.data.vault}>
              <SourceReviewNotice />
            </CommandScope>
          )}
          <SmarterDecisionsTip config={config.data} onChanged={() => void config.refresh()} />
        </>
      )}
      {/* Sessions stays mounted so its terminal clients survive navigation. */}
      <div
        hidden={!startView && view.kind !== 'grid' && !sessionView}
        className={sessionView ? 'h-full' : startView ? 'min-h-0 flex-1' : undefined}
      >
        <OpenSessionDraft
          value={(draft) => {
            if (props.sharedRequest) {
              toast('Finish reviewing the shared request in API Studio first.');
              navigate({ kind: 'api' });
              return;
            }
            setApiDraft(draft);
            navigate({ kind: 'api' });
          }}
        >
          <SessionsScreen
            onAddProject={props.onAddProject}
            gridMode={view.kind === 'grid'}
            gridGroups={config.data?.grid?.groups}
            onGridGroupsChanged={() => void config.refresh()}
            selectedSession={view.kind === 'session' ? view.id : undefined}
            projects={projects.data ?? (needsProfileSetup ? [] : undefined)}
            projectsError={needsProfileSetup ? undefined : projects.error}
            onRetryProjects={() => void projects.refresh()}
            onProjectsChanged={() => void projects.refresh()}
            onRowsChange={props.onRowsChange}
            onLoaded={props.onSessionsLoaded}
            names={namesSessions(config.data)}
            onSessions={() => navigate({ kind: 'sessions' })}
            onProject={(name) => navigate({ kind: 'project', name })}
            archiveSessionRequest={props.archiveSessionRequest}
            dependencySessionRequest={props.dependencySessionRequest}
            shareSessionRequest={props.shareSessionRequest}
            terminalPreferences={config.data?.terminal}
            sharing={config.data}
            savedPrompts={prompts.data}
            promptInsertRequest={props.promptInsertRequest}
            onSelectSession={(id) => navigate({ kind: 'session', id })}
            fileRequest={props.fileRequest}
          />
        </OpenSessionDraft>
      </div>
      {view.kind === 'project' &&
        (project ? (
          <ProjectScreen
            key={project.name}
            project={project}
            view={view}
            lastTab={projectTabs[project.name]}
            onTabChange={(tab) => setProjectTabs((tabs) => ({ ...tabs, [project.name]: tab }))}
            onFilesDirtyChange={props.onFilesDirtyChange}
            sessions={props.sessions}
            onSession={(id) => navigate({ kind: 'session', id })}
            onNewSession={(project, location, checkout) =>
              props.onNewSession({ project, location, checkout })
            }
            onAgentSettings={() => navigate({ kind: 'doctor' })}
            onChanged={() => void projects.refresh()}
            onUnregistered={() => props.onProjectUnregistered(project.name)}
            fileRequest={props.fileRequest}
          />
        ) : projects.busy || !projects.data ? (
          <Muted>Loading project...</Muted>
        ) : (
          <Muted>Project unavailable. Choose another project from the sidebar.</Muted>
        ))}
      {view.kind === 'doctor' && <DoctorScreen doctor={props.doctor} />}
      <SideWindow window={studio.side} shown={studioShown} layerClassName="studio-layer">
        <KeptScreen shown={studioShown}>
          <ApiStudioScreen
            studioWindow={studio}
            onDirtyChange={props.onApiDirtyChange}
            draft={apiDraft}
            sharedRequest={props.sharedRequest}
            clearDraft={() => setApiDraft(undefined)}
            projects={projects.data ?? []}
            sessions={props.sessions}
            onSession={(id) => fromStudio({ kind: 'session', id })}
            onFile={(name, file) => fromStudio({ kind: 'project', name, tab: 'files', file })}
          />
        </KeptScreen>
      </SideWindow>
      {/* Logs stays mounted, hidden, once visited, so it is as left when shown again. */}
      <div className={logsView ? 'flex min-w-0 flex-1 flex-col px-6 py-5' : 'hidden'}>
        <CloudLogsKeptScreen
          view={logsView ? view : undefined}
          onView={(next) => navigate({ kind: 'logs', ...next })}
          onSession={(id) => navigate({ kind: 'session', id })}
        />
      </div>
      {reviews && (
        <KeptScreen shown={isReviews(view)}>
          <ReviewsScreen
            view={reviews}
            onView={navigate}
            project={props.reviewsProject}
            onProject={props.onReviewsProject}
            sessions={props.sessions}
            projects={projects.data}
          >
            {reviews.kind === 'prs-setup' && (
              <PrSetupScreen
                key={reviews.project}
                project={reviews.project}
                onSession={(id) => navigate({ kind: 'session', id })}
              />
            )}
            {reviews.kind === 'pr' && (
              <PrScreen
                key={prKey(reviews)}
                project={reviews.project}
                number={reviews.number}
                sessions={props.sessions}
                agent={projects.data?.find((p) => p.name === reviews.project)?.agent}
                at={reviews.at}
                onBack={() =>
                  navigate({
                    kind: 'reviews',
                    ...(props.reviewsProject ? { project: props.reviewsProject } : {}),
                  })
                }
              />
            )}
          </ReviewsScreen>
        </KeptScreen>
      )}
      {view.kind === 'tasks' && (
        <TasksScreen
          projects={projects.data ?? []}
          sessions={props.sessions}
          onSession={(id) => navigate({ kind: 'session', id })}
        />
      )}
      {view.kind === 'needs-you' && <NeedsYouScreen key={view.item?.id} opened={view.item} />}
      {view.kind === 'bot-group' && (
        <GroupScreen
          key={`${view.id} ${view.settings ?? ''}`}
          id={view.id}
          settings={view.settings}
        />
      )}
      {view.kind === 'office' && (
        <OfficeScreen
          sessions={props.sessions}
          projects={projects.data}
          onSession={(id) => navigate({ kind: 'session', id })}
        />
      )}
      {view.kind === 'impact' && (
        <ImpactScreen
          key={JSON.stringify([view.project, view.session])}
          project={view.project}
          session={view.session}
          onSession={(id) => navigate({ kind: 'session', id })}
        />
      )}
      {view.kind === 'vault' && (
        <VaultScreen
          key={JSON.stringify([config.data?.vault, view.query])}
          query={view.query}
          path={view.path}
          opened={view}
          onSettings={props.onVaultSettings}
        />
      )}
      {view.kind === 'help' && <HelpScreen />}
      {view.kind === 'prompts' && <SavedPromptsScreen />}
      {view.kind === 'automations' && <AutomationsScreen opened={view} />}
      {view.kind === 'backup' && <BackupScreen />}
      {view.kind === 'company' && <CompanyGuideScreen onClose={props.onCloseGuide} />}
      {view.kind === 'onboarding' && unready && (
        <MachineNotSetUp
          machine={unready}
          config={config.data}
          onReady={() => navigate({ kind: 'sessions' })}
        />
      )}
      {view.kind === 'onboarding' && !unready && (
        <OnboardingScreen
          doctor={props.doctor}
          config={config.data}
          projects={projects.data ?? []}
          onInitialised={props.onProfileInitialised}
          onConfigChanged={config.refresh}
          onProjectsChanged={projects.refresh}
          onDone={(session) =>
            navigate(session ? { kind: 'session', id: session } : { kind: 'sessions' })
          }
        />
      )}
    </main>
  );
}

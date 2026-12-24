import type { ProjectRow, TreeRow } from '@mesa/core';
import { FilesTab } from '@/features/files/FilesTab';
import { GitTab } from '@/features/git/GitTab';
import { PutOnGitHub } from '@/features/prs/setup/PutOnGitHub';
import type { SessionLocation } from '@/features/sessions/start/useStartSession';
import type { ProjectTab, WorkspaceView } from '@/lib/window/workspaceView';
import { ImportTab } from './import/ImportTab';
import { OverviewTab } from './overview/OverviewTab';
import { ProjectHeader } from './ProjectHeader';
import { ProjectTabBar } from './ProjectTabBar';
import { SettingsTab } from './settings/SettingsTab';
import { useProjectPage } from './useProjectPage';

/** The selected project's page: its sessions and worktrees, context, Git, files and settings. */
export function ProjectScreen(props: {
  project: ProjectRow;
  /** The view that opened it: each new one goes to the tab or the file it names. */
  view?: Extract<WorkspaceView, { kind: 'project' }>;
  /** The tab it was left on, so coming back keeps it. */
  lastTab?: ProjectTab;
  onTabChange?: (tab: ProjectTab) => void;
  sessions: readonly TreeRow[];
  onSession: (id: string) => void;
  onChanged: () => void;
  onUnregistered: () => void;
  onFilesDirtyChange: (dirty: boolean) => void;
  /** A session at once, in `checkout` (an existing linked worktree) when given. */
  onNewSession: (project: string, kind: SessionLocation, checkout?: string) => void;
  onAgentSettings: () => void;
}) {
  const { project } = props;
  const page = useProjectPage(props);
  const { tab, acting, act } = page;
  return (
    <section data-testid="project-workspace" className="space-y-5">
      <ProjectHeader
        project={project}
        acting={acting}
        act={act}
        onChanged={props.onChanged}
        onUnregistered={props.onUnregistered}
      />
      {page.dialog}
      <ProjectTabBar
        project={project.name}
        tab={tab}
        gitChanges={page.gitChanges}
        onTab={page.changeTab}
      />
      {tab === 'overview' ? (
        <OverviewTab
          project={project}
          sessions={props.sessions}
          worktrees={page.worktrees}
          state={page.overview}
          acting={acting}
          act={act}
          onSession={props.onSession}
          onNewSession={props.onNewSession}
          onChanges={page.showChanges}
          onChanged={props.onChanged}
        />
      ) : tab === 'import' ? (
        <ImportTab key={project.name} project={project.name} onStartSession={page.startFrom} />
      ) : tab === 'git' ? (
        <div className="space-y-3">
          <PutOnGitHub project={project.name} shape="banner" />
          <GitTab
            key={project.name}
            project={project.name}
            initialCheckout={page.gitCheckout}
            onChanged={page.gitChanged}
            onOpenFile={page.openFile}
          />
        </div>
      ) : tab === 'files' ? (
        <FilesTab
          key={project.name}
          project={project.name}
          root={project.path}
          tabs={page.files}
          target={page.file}
        />
      ) : (
        <SettingsTab
          key={page.arrivals}
          project={project.name}
          leave={page.leave}
          onDirtyChange={page.setDocumentDirty}
          onAgentSettings={props.onAgentSettings}
        />
      )}
    </section>
  );
}

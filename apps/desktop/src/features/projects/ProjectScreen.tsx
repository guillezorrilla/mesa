import type { ProjectRow, TreeRow } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import { FilesTab } from '@/features/files/FilesTab';
import { useFileTabs, useTabsState } from '@/features/files/tabs/useFileTabs';
import { useGitChangeCount } from '@/features/git/changes/useGitChangeCount';
import { GitTab } from '@/features/git/GitTab';
import { PutOnGitHub } from '@/features/prs/setup/PutOnGitHub';
import type { SessionLocation } from '@/features/sessions/start/useStartSession';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import type { ProjectTab, WorkspaceView } from '@/lib/window/workspaceView';
import { ImportTab } from './import/ImportTab';
import { OverviewTab } from './overview/OverviewTab';
import { useOverviewState } from './overview/useOverviewState';
import { ProjectHeader } from './ProjectHeader';
import { ProjectTabBar } from './ProjectTabBar';
import { SettingsTab } from './settings/SettingsTab';
import { useLeaveDocument } from './useLeaveDocument';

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
  const { project, view } = props;
  const [tab, setTab] = useState<ProjectTab>(view?.tab ?? props.lastTab ?? 'overview');
  // Counts the arrivals on a tab: Settings starts over on each, without an edit just discarded.
  const [arrivals, setArrivals] = useState(0);
  useEffect(() => {
    if (view?.file) setTab('files');
    else if (view?.tab) {
      setTab(view.tab);
      setArrivals((last) => last + 1);
    }
  }, [view]);
  const tabChanged = useEffectEvent((next: ProjectTab) => props.onTabChange?.(next));
  useEffect(() => tabChanged(tab), [tab]);
  // The open files are the page's own: they keep their text while another tab shows, so only a
  // document of Settings asks before the tab changes, and leaving the page asks for both.
  const files = useFileTabs({ key: `mesa.files.${project.name}`, project: project.name });
  useTabsState(files);
  const filesHeld = files.holds();
  // The page only goes with edits held once the person chose to lose them.
  useEffect(() => files.discard, [files]);
  const [documentDirty, setDocumentDirty] = useState(false);
  const { onFilesDirtyChange } = props;
  useEffect(
    () => onFilesDirtyChange(filesHeld || documentDirty),
    [filesHeld, documentDirty, onFilesDirtyChange],
  );
  const { leave, dialog } = useLeaveDocument({
    dirty: documentDirty,
    onDiscard: () => setDocumentDirty(false),
  });
  const overview = useOverviewState();
  const worktrees = useCommand('worktrees.list', { project: project.name });
  const [gitRevision, setGitRevision] = useState(0);
  // The worktree the Git tab was opened on from the Overview.
  const [gitCheckout, setGitCheckout] = useState<string>();
  const gitChanges = useGitChangeCount(project.name, gitRevision);
  const { acting, act } = useAct();
  const run = useRun();
  // Start session on an imported item: its goal fills in the Overview's composer, to edit there.
  const startFrom = (from: string) =>
    void act(async () => {
      const built = await run('imports.goal', { project: project.name, from });
      if (!built) return undefined;
      overview.setDraft({ from: built.id, title: built.title, goal: built.goal });
      setTab('overview');
      return undefined;
    });
  return (
    <section data-testid="project-workspace" className="space-y-5">
      <ProjectHeader
        project={project}
        acting={acting}
        act={act}
        onChanged={props.onChanged}
        onUnregistered={props.onUnregistered}
      />
      {dialog}
      <ProjectTabBar
        project={project.name}
        tab={tab}
        gitChanges={gitChanges}
        onTab={(next) => {
          if (next === tab) return;
          leave(() => {
            setGitCheckout(undefined);
            setTab(next);
          });
        }}
      />
      {tab === 'overview' ? (
        <OverviewTab
          project={project}
          sessions={props.sessions}
          worktrees={worktrees}
          state={overview}
          acting={acting}
          act={act}
          onSession={props.onSession}
          onNewSession={props.onNewSession}
          onChanges={(checkout) => {
            setGitCheckout(checkout);
            setTab('git');
          }}
          onChanged={props.onChanged}
        />
      ) : tab === 'import' ? (
        <ImportTab key={project.name} project={project.name} onStartSession={startFrom} />
      ) : tab === 'git' ? (
        <div className="space-y-3">
          <PutOnGitHub project={project.name} shape="banner" />
          <GitTab
            key={project.name}
            project={project.name}
            initialCheckout={gitCheckout}
            onChanged={() => setGitRevision((last) => last + 1)}
          />
        </div>
      ) : tab === 'files' ? (
        <FilesTab
          key={project.name}
          project={project.name}
          root={project.path}
          tabs={files}
          target={view?.file}
        />
      ) : (
        <SettingsTab
          key={arrivals}
          project={project.name}
          leave={leave}
          onDirtyChange={setDocumentDirty}
          onAgentSettings={props.onAgentSettings}
        />
      )}
    </section>
  );
}

import type { ProjectRow } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import type { FileRequest } from '@/features/files/quick/useQuickOpen';
import { useFilesHeld } from '@/features/files/tabs/useFileTabs';
import { useGitChangeCount } from '@/features/git/changes/useGitChangeCount';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import type { GitPlace, ProjectTab, WorkspaceView } from '@/lib/window/workspaceView';
import { useOverviewState } from './overview/useOverviewState';
import { useLeaveDocument } from './useLeaveDocument';
import { useProjectFiles } from './useProjectFiles';

/** The project page's state: its tab, what is unsaved on it, and what its tabs share. */
export function useProjectPage(props: {
  project: ProjectRow;
  view?: Extract<WorkspaceView, { kind: 'project' }>;
  lastTab?: ProjectTab;
  onTabChange?: (tab: ProjectTab) => void;
  onFilesDirtyChange: (dirty: boolean) => void;
  fileRequest?: FileRequest;
}) {
  const { project, view } = props;
  const [tab, setTab] = useState<ProjectTab>(
    view?.file ? 'files' : (view?.tab ?? props.lastTab ?? 'overview'),
  );
  // Counts the arrivals on a tab: Settings starts over on each, without an edit just discarded.
  const [arrivals, setArrivals] = useState(0);
  // Each new view goes to the tab or the file it names.
  const [arrivedBy, setArrivedBy] = useState(view);
  // What the Git tab was opened on, from the Overview or by the view.
  const [gitAt, setGitAt] = useState<GitPlace | undefined>(view?.git);
  if (view !== arrivedBy) {
    setArrivedBy(view);
    if (view?.file) setTab('files');
    else if (view?.tab) {
      setTab(view.tab);
      setGitAt(view.git);
      setArrivals(arrivals + 1);
    }
  }
  const tabChanged = useEffectEvent((next: ProjectTab) => props.onTabChange?.(next));
  useEffect(() => tabChanged(tab), [tab]);
  const [gitRevision, setGitRevision] = useState(0);
  const [documentDirty, setDocumentDirty] = useState(false);
  const { leave, dialog } = useLeaveDocument({
    dirty: documentDirty,
    onDiscard: () => setDocumentDirty(false),
  });
  /** Goes to `next`, once an unsaved document may be left. */
  const changeTab = (next: ProjectTab, then?: () => void) => {
    if (next === tab) return then?.();
    leave(() => {
      setGitAt(undefined);
      setTab(next);
      then?.();
    });
  };
  // The open files are the page's own: they keep their text while another tab shows, so only a
  // document of Settings asks before the tab changes, and leaving the page asks for both.
  const files = useProjectFiles({
    project: project.name,
    request: props.fileRequest,
    toFiles: (then) => changeTab('files', then),
  });
  const { tabs } = files;
  const filesHeld = useFilesHeld(tabs);
  // The page only goes with edits held once the person chose to lose them.
  useEffect(() => tabs.discard, [tabs]);
  const dirtyChanged = useEffectEvent((next: boolean) => props.onFilesDirtyChange(next));
  // Each says so by itself: discarding clears the app's flag while the other may still hold edits,
  // and so may this page when the way was to another part of it (`view`).
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new view says it again.
  useEffect(() => dirtyChanged(filesHeld || documentDirty), [filesHeld, documentDirty, view]);
  const overview = useOverviewState();
  const worktrees = useCommand('worktrees.list', { project: project.name });
  const gitChanges = useGitChangeCount(project.name, gitRevision);
  const { acting, act } = useAct();
  const run = useRun();
  // Start session on an imported item: its goal fills in the Overview's composer, to edit there.
  const startFrom = (from: string) =>
    void act(async () => {
      const built = await run('imports.goal', { project: project.name, from });
      if (!built) return undefined;
      overview.setDraft({
        from: from.startsWith('raw/') ? from : built.id,
        title: built.title,
        goal: built.goal,
      });
      setTab('overview');
      return undefined;
    });
  return {
    tab,
    changeTab,
    arrivals,
    files,
    setDocumentDirty,
    leave,
    dialog,
    overview,
    worktrees,
    gitChanges,
    gitChanged: () => setGitRevision((last) => last + 1),
    gitAt,
    /** Opens the Git tab on a worktree. */
    showChanges: (checkout?: string) => {
      setGitAt({ checkout });
      setTab('git');
    },
    acting,
    act,
    startFrom,
  };
}

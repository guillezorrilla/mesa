import type { ProjectRow } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import { useFileTabs, useTabsState } from '@/features/files/tabs/useFileTabs';
import { useGitChangeCount } from '@/features/git/changes/useGitChangeCount';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import type { ProjectTab, WorkspaceView } from '@/lib/window/workspaceView';
import { useOverviewState } from './overview/useOverviewState';
import { useLeaveDocument } from './useLeaveDocument';

/** The project page's state: its tab, what is unsaved on it, and what its tabs share. */
export function useProjectPage(props: {
  project: ProjectRow;
  view?: Extract<WorkspaceView, { kind: 'project' }>;
  lastTab?: ProjectTab;
  onTabChange?: (tab: ProjectTab) => void;
  onFilesDirtyChange: (dirty: boolean) => void;
}) {
  const { project, view } = props;
  const [tab, setTab] = useState<ProjectTab>(
    view?.file ? 'files' : (view?.tab ?? props.lastTab ?? 'overview'),
  );
  // Counts the arrivals on a tab: Settings starts over on each, without an edit just discarded.
  const [arrivals, setArrivals] = useState(0);
  // Each new view goes to the tab or the file it names.
  const [arrivedBy, setArrivedBy] = useState(view);
  if (view !== arrivedBy) {
    setArrivedBy(view);
    if (view?.file) setTab('files');
    else if (view?.tab) {
      setTab(view.tab);
      setArrivals(arrivals + 1);
    }
  }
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
  const dirtyChanged = useEffectEvent((next: boolean) => props.onFilesDirtyChange(next));
  // Each says so by itself: discarding clears the app's flag while the other may still hold edits,
  // and so may this page when the way was to another part of it (`view`).
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new view says it again.
  useEffect(() => dirtyChanged(filesHeld || documentDirty), [filesHeld, documentDirty, view]);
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
  return {
    tab,
    /** Goes to `next`, once an unsaved document may be left. */
    changeTab: (next: ProjectTab) => {
      if (next === tab) return;
      leave(() => {
        setGitCheckout(undefined);
        setTab(next);
      });
    },
    arrivals,
    files,
    setDocumentDirty,
    leave,
    dialog,
    overview,
    worktrees,
    gitChanges,
    gitChanged: () => setGitRevision((last) => last + 1),
    gitCheckout,
    /** Opens the Git tab on a worktree. */
    showChanges: (checkout?: string) => {
      setGitCheckout(checkout);
      setTab('git');
    },
    acting,
    act,
    startFrom,
  };
}

import type { ProjectRow, TreeRow } from '@mesa/core';
import { actionable } from '@mesa/core/browser';
import { Folder, MoreHorizontal } from 'lucide-react';
import { useEffect, useEffectEvent, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { AutomationsTab } from '@/features/automations/AutomationsTab';
import { FilesTab } from '@/features/files/FilesTab';
import { useGitChangeCount } from '@/features/git/changes/useGitChangeCount';
import { GitTab } from '@/features/git/GitTab';
import { ImpactTab } from '@/features/impact/ImpactTab';
import { InstructionsTab } from '@/features/instructions/InstructionsTab';
import { ReviewsTab } from '@/features/prs/list/ReviewsTab';
import { PutOnGitHub } from '@/features/prs/setup/PutOnGitHub';
import { useSharedPrs } from '@/features/prs/usePrs';
import { SkillsTab } from '@/features/skills/SkillsTab';
import { TicketsTab } from '@/features/tickets/TicketsTab';
import { VaultTab } from '@/features/vault/VaultTab';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { ProjectActionsMenu } from './actions/ProjectActionsMenu';
import { ImportTab } from './import/ImportTab';
import { OverviewTab } from './overview/OverviewTab';
import { useOverviewState } from './overview/useOverviewState';
import { ProjectTabBar } from './ProjectTabBar';

/** A project page's tabs. */
export type ProjectTab =
  | 'overview'
  | 'vault'
  | 'impact'
  | 'import'
  | 'tickets'
  | 'reviews'
  | 'git'
  | 'files'
  | 'skills'
  | 'instructions'
  | 'automations';

/** The selected project's existing information and effective skills, in its own workspace. */
export function ProjectScreen(props: {
  project: ProjectRow;
  vault?: string;
  /** The tab it opens on: the one it was left on, so coming back keeps it. */
  initialTab?: ProjectTab;
  onTabChange?: (tab: ProjectTab) => void;
  sessions: readonly TreeRow[];
  onSession: (id: string) => void;
  /** Opens the Vault screen with this item selected. */
  onVaultItem: (path: string) => void;
  onChanged: () => void;
  onUnregistered: () => void;
  filesDirty: boolean;
  file?: { checkout: string; path: string; line: number };
  onFilesDirtyChange: (dirty: boolean) => void;
  /** A session at once, in `checkout` (an existing linked worktree) when given. */
  onNewSession: (
    project: string,
    kind: 'main' | 'worktree' | 'terminal',
    checkout?: string,
  ) => void;
  onAgentSettings: () => void;
  /** Opens the screen that connects the project's PR provider (gh or twg). */
  onPrSetup: (project: string) => void;
  /** Opens one of the project's pull requests. */
  onPr: (number: number) => void;
}) {
  const { project } = props;
  const [tab, setTab] = useState<ProjectTab>(props.initialTab ?? 'overview');
  useEffect(() => {
    if (props.file) setTab('files');
  }, [props.file]);
  const tabChanged = useEffectEvent((next: ProjectTab) => props.onTabChange?.(next));
  useEffect(() => tabChanged(tab), [tab]);
  const overview = useOverviewState(project);
  const worktrees = useCommand('worktrees.list', { project: project.name });
  const [gitRevision, setGitRevision] = useState(0);
  // The worktree the Git tab was opened on from the Overview.
  const [gitCheckout, setGitCheckout] = useState<string>();
  const gitChanges = useGitChangeCount(project.name, gitRevision);
  // The count comes from the app's one read of every project; only the Reviews tab reads its own.
  const prs = useSharedPrs();
  const reviews =
    prs?.list.data?.prs.filter((pr) => pr.project === project.name && actionable(pr.bucket))
      .length ?? 0;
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
    <section data-testid="project-workspace" className="space-y-6">
      <div className="flex items-center gap-3">
        <span className="flex size-10 items-center justify-center rounded-xl bg-card text-ring">
          <Folder aria-hidden className="size-5" />
        </span>
        <div className="min-w-0 flex-1">
          <h2 className="text-xl font-semibold tracking-tight">{project.label}</h2>
          <p className="sr-only">
            {project.name} · {project.path}
          </p>
        </div>
        <ProjectActionsMenu
          project={project}
          acting={acting}
          act={act}
          onChanged={props.onChanged}
          onUnregistered={props.onUnregistered}
        >
          <IconButton label="Project actions" icon={MoreHorizontal} data-testid="project-menu" />
        </ProjectActionsMenu>
      </div>
      <ProjectTabBar
        project={project.name}
        tab={tab}
        gitChanges={gitChanges}
        reviews={reviews}
        filesDirty={props.filesDirty}
        onTab={(next) => {
          setGitCheckout(undefined);
          setTab(next);
        }}
        onDiscard={() => props.onFilesDirtyChange(false)}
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
        />
      ) : tab === 'vault' ? (
        <VaultTab
          key={props.vault}
          vault={props.vault}
          project={project.name}
          onItem={props.onVaultItem}
          onImport={() => setTab('import')}
        />
      ) : tab === 'impact' ? (
        <ImpactTab key={project.name} project={project.name} onSession={props.onSession} />
      ) : tab === 'import' ? (
        <ImportTab key={project.name} project={project.name} onStartSession={startFrom} />
      ) : tab === 'tickets' ? (
        <TicketsTab key={project.name} project={project.name} onSession={props.onSession} />
      ) : tab === 'reviews' ? (
        <ReviewsTab
          key={project.name}
          project={project.name}
          onSetup={(row) => props.onPrSetup(row.project)}
          onOpen={(pr) => props.onPr(pr.number)}
        />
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
          onDirtyChange={props.onFilesDirtyChange}
          target={props.file}
        />
      ) : tab === 'skills' ? (
        <SkillsTab
          project={project.name}
          onDirtyChange={props.onFilesDirtyChange}
          onAgentSettings={props.onAgentSettings}
        />
      ) : tab === 'instructions' ? (
        <InstructionsTab project={project.name} onDirtyChange={props.onFilesDirtyChange} />
      ) : (
        <AutomationsTab key={project.name} project={project.name} />
      )}
    </section>
  );
}

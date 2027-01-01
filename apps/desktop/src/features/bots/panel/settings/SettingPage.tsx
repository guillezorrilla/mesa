import { GENERAL_PROJECT } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Switch } from '@/components/ui/switch';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useCommand } from '@/lib/calls/useCommand';
import { SettingLine } from '../../edit/SettingLine';
import { SkillsField } from '../../edit/SkillsField';
import { type BotDraft, useBotChange } from '../../edit/useBotChange';
import type { Bots } from '../../useBots';
import { ConnectorsTab } from '../connectors/ConnectorsTab';
import { MemoryPage } from '../memory/MemoryPage';
import { ScheduleTab } from '../schedule/ScheduleTab';
import { AboutPage } from './AboutPage';
import { AdvisorPage } from './AdvisorPage';
import { AppsPage } from './AppsPage';
import { AskersPage } from './AskersPage';
import type { SettingsWork } from './BotSettings';
import { ModelPage } from './ModelPage';
import { PermissionsPage } from './PermissionsPage';
import type { SettingsPage } from './pages';
import { SavedInput } from './SavedInput';
import { WorkersPage } from './WorkersPage';

/** What the page of a saved setting is given. */
export type PageProps = { bots: Bots; work: SettingsWork; draft: BotDraft };

/** One page of a bot's settings. What keeps a list of its own saves that itself. */
export function SettingPage(props: {
  bots: Bots;
  work: SettingsWork;
  page: SettingsPage;
  onPage: (page: SettingsPage) => void;
}) {
  const { bots, work, page } = props;
  if (page === 'schedule') return <ScheduleTab work={work} />;
  if (page === 'connectors')
    return <ConnectorsTab work={work} onProject={() => props.onPage('project')} />;
  if (page === 'apps') return <AppsPage bot={work.bot} onChanged={work.refresh} />;
  if (page === 'memory') return <MemoryPage bot={work.bot} onChanged={work.refresh} />;
  if (page === 'askers')
    return <AskersPage work={work} onConnectors={() => props.onPage('connectors')} />;
  return <SavedPage bots={bots} work={work} page={page} />;
}

const PAGES: Record<
  Exclude<SettingsPage, 'schedule' | 'connectors' | 'apps' | 'askers' | 'memory'>,
  (props: PageProps) => ReactNode
> = {
  about: AboutPage,
  project: ProjectPage,
  model: ModelPage,
  permissions: PermissionsPage,
  workers: WorkersPage,
  budget: BudgetPage,
  advisor: AdvisorPage,
  branch: BranchPage,
  sessions: SessionsPage,
  skills: SkillsPage,
  notifications: NotificationsPage,
};

function SavedPage({ bots, work, page }: Omit<PageProps, 'draft'> & { page: keyof typeof PAGES }) {
  const draft = useBotChange(work.detail, async (name) => {
    await bots.refresh();
    // Renamed, its old name has nothing to read.
    if (name === work.detail.name) await work.refresh();
  });
  const Page = PAGES[page];
  return (
    <div className="space-y-5 px-4 pt-1">
      <Page bots={bots} work={work} draft={draft} />
      {draft.refused && <ErrorLine>{draft.refused}</ErrorLine>}
    </div>
  );
}

function ProjectPage({ draft }: PageProps) {
  const projects = useCommand('projects.list').data;
  return (
    <SettingLine
      label="Where its chat runs"
      htmlFor="bot-project"
      hint="Its workers can start in any project."
      waits={draft.waits('project')}
      control={
        <div className="w-full">
          <ProjectField
            id="bot-project"
            framed
            projects={projects}
            general
            value={draft.words.project || GENERAL_PROJECT}
            onChange={(name) => draft.edit({ project: name === GENERAL_PROJECT ? '' : name })}
          />
        </div>
      }
    />
  );
}

function BudgetPage({ work, draft }: PageProps) {
  return (
    <SettingLine
      label="Dollars a week, estimated"
      htmlFor="bot-budget"
      hint="Past it, its Heartbeat, check-ins, monitors and other scheduled rules stop. 0 is no budget."
      waits={draft.waits('budgetUsdPerWeek')}
      control={
        <SavedInput
          id="bot-budget"
          type="number"
          min={0}
          step="any"
          className="w-28"
          saved={String(work.detail.budgetUsdPerWeek)}
          onSave={(budgetUsdPerWeek) => draft.edit({ budgetUsdPerWeek })}
          onRevert={draft.forgive}
        />
      }
    />
  );
}

function BranchPage({ work, draft }: PageProps) {
  const { branchPrefix, name } = work.detail;
  return (
    <SettingLine
      label="Its branch names start with"
      htmlFor="bot-branch-prefix"
      hint={`Its branch is ${branchPrefix}${name}`}
      waits={draft.waits('branchPrefix')}
      control={
        <SavedInput
          id="bot-branch-prefix"
          className="w-36"
          saved={branchPrefix}
          onSave={(next) => draft.edit({ branchPrefix: next })}
          onRevert={draft.forgive}
        />
      }
    />
  );
}

function SessionsPage({ draft }: PageProps) {
  return (
    <SettingLine
      label="Show in the Sessions list"
      htmlFor="bot-show-in-sessions"
      hint="Its sessions also appear under their project."
      waits={draft.waits('showInSessions')}
      control={
        <Switch
          id="bot-show-in-sessions"
          checked={draft.words.showInSessions === 'true'}
          onCheckedChange={(on) => draft.edit({ showInSessions: String(on) })}
        />
      }
    />
  );
}

function SkillsPage({ draft }: PageProps) {
  return (
    <SettingLine
      label="Mesa skills"
      hint="Its sessions get these beside their project's own."
      waits={draft.waits('skills')}
      control={
        <SkillsField
          skills={draft.words.skills.split(',').filter(Boolean)}
          onChange={(skills) => draft.edit({ skills: skills.join(',') })}
        />
      }
    />
  );
}

function NotificationsPage({ draft }: PageProps) {
  return (
    <SettingLine
      label="Mute notifications"
      htmlFor="bot-muted"
      hint="No banner, sound or phone push. What is new stays unread, here and in the Inbox."
      control={
        <Switch
          id="bot-muted"
          checked={draft.words.muted === 'true'}
          onCheckedChange={(on) => draft.edit({ muted: String(on) })}
        />
      }
    />
  );
}

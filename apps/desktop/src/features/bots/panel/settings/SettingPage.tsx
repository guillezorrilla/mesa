import type { ReactNode } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { SettingLine } from '../../edit/SettingLine';
import { SkillsField } from '../../edit/SkillsField';
import type { BotDraft } from '../../edit/useBotChange';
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
import { NoticesPage } from './NoticesPage';
import { OthersPage } from './OthersPage';
import { PermissionsPage } from './PermissionsPage';
import { ProjectPage } from './ProjectPage';
import type { SettingsPage } from './pages';
import { useSettingsDraft } from './useSettingsDraft';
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
  advisor: AdvisorPage,
  others: OthersPage,
  skills: SkillsPage,
  notices: NoticesPage,
};

function SavedPage({ bots, work, page }: Omit<PageProps, 'draft'> & { page: keyof typeof PAGES }) {
  const draft = useSettingsDraft(bots, work);
  const Page = PAGES[page];
  return (
    <div className="space-y-5 px-4 pt-1">
      <Page bots={bots} work={work} draft={draft} />
      {draft.refused && <ErrorLine>{draft.refused}</ErrorLine>}
    </div>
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

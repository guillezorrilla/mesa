import type { BotDetail } from '@mesa/core';
import { AGENT_LABELS, effortLabel, modelLabel } from '@mesa/core/browser';
import {
  Bell,
  BellOff,
  Blocks,
  Bot as BotIcon,
  Brain,
  CalendarClock,
  ChevronRight,
  Folder,
  GraduationCap,
  type LucideIcon,
  Plug,
  ShieldCheck,
  Trash2,
  UserRoundCheck,
  Users,
  Waypoints,
  Wrench,
} from 'lucide-react';
import type { ReactNode } from 'react';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { ErrorLine } from '@/components/status/ErrorLine';
import { useCommand } from '@/lib/calls/useCommand';
import { advisorsOf, isAdvisor, modeLabels } from '../../advisor/advisors';
import { BotAvatar } from '../../avatar/BotAvatar';
import { botLabel } from '../../botName';
import { MODES } from '../../edit/modes';
import type { Bots } from '../../useBots';
import { peopleWords } from '../connectors/placeWords';
import { HomeRow, RowValue } from '../home/HomeRow';
import { wakes } from '../runWords';
import type { SettingsWork } from './BotSettings';
import { BranchRow, BudgetRow, SessionsRow, StaleRow } from './InlineSettings';
import { noticesWords } from './page/noticeKinds';
import { PAGE_TITLES, type SettingsPage } from './pages';
import { useSettingsDraft } from './useSettingsDraft';

/**
 * Every setting of a bot with what it is now, in groups. One of a switch or a value changes here; the
 * others open their page.
 */
export function SettingsList({
  bots,
  work,
  onPage,
}: {
  bots: Bots;
  work: SettingsWork;
  onPage: (page: SettingsPage) => void;
}) {
  const bot = work.detail;
  const draft = useSettingsDraft(bots, work);
  const slack = useCommand('slack.status').data;
  const { asks } = bot;
  const row = (page: SettingsPage, Icon: LucideIcon, value: string) => (
    <li key={page}>
      <HomeRow
        mark={<Icon aria-hidden className="text-muted-foreground" />}
        title={PAGE_TITLES[page]}
        onClick={() => onPage(page)}
      >
        <RowValue>{value}</RowValue>
        <ChevronRight aria-hidden className="text-muted-foreground" />
      </HomeRow>
    </li>
  );
  const model = bot.model ? modelLabel(bot.model) : 'default model';
  const places = [
    slack?.status === 'connected' && 'Slack',
    ...asks.places.map((each) => asks.on && each.state === 'ready' && each.on && each.name),
  ].filter(Boolean);
  const on = wakes(bot).length;
  const waits = bot.waits.length;
  const schedule = [on && `${on} on`, waits && `${waits} ${waits === 1 ? 'wait' : 'waits'} set`]
    .filter(Boolean)
    .join(', ');
  return (
    <div className="space-y-4 px-4">
      <ul>
        <li>
          <HomeRow
            mark={<BotAvatar avatar={bot.avatar} size={32} />}
            title={botLabel(bot.name)}
            note={bot.purpose || 'Say what it is for'}
            onClick={() => onPage('about')}
          >
            <ChevronRight aria-hidden className="text-muted-foreground" />
          </HomeRow>
        </li>
      </ul>
      <Group name="Runs with">
        {row(
          'project',
          Folder,
          [bot.project ?? 'General', ...(bot.otherProjects ?? [])].join(', '),
        )}
        {row(
          'model',
          BotIcon,
          [AGENT_LABELS[bot.agent], model, bot.effort && effortLabel(bot.effort)]
            .filter(Boolean)
            .join(', '),
        )}
      </Group>
      <Group name="How it works">
        {row(
          'permissions',
          ShieldCheck,
          MODES.find(([mode]) => mode === bot.permissionMode)?.[1] ?? bot.permissionMode,
        )}
        {row('workers', Users, workersWords(bot))}
        {row('schedule', CalendarClock, schedule || 'Nothing on')}
        {isAdvisor(bot)
          ? row('advisor', GraduationCap, bot.advisorMode ? modeLabels[bot.advisorMode] : 'Advises')
          : (bot.advisor || advisorsOf(bots.bots).length > 0) &&
            row('advisor', GraduationCap, bot.advisor ? botLabel(bot.advisor) : 'Nobody')}
        {row(
          'memory',
          Brain,
          bot.memory.length === 1 ? '1 line' : `${bot.memory.length || 'No'} lines`,
        )}
        {row('skills', Wrench, bot.skills.join(', ') || 'None')}
        <BudgetRow work={work} draft={draft} />
        <StaleRow work={work} draft={draft} />
        <BranchRow work={work} draft={draft} />
      </Group>
      <Group name="Who can reach it">
        {row('connectors', Plug, places.join(', ') || 'In its chat only')}
        {row(
          'askers',
          UserRoundCheck,
          peopleWords({
            askers: [...asks.askers, ...(slack?.connected && slack.asks ? slack.askers : [])],
          }),
        )}
      </Group>
      <Group name="What it can use">
        {row('apps', Blocks, bot.appsOff?.length ? 'Some off' : 'All on')}
        {row('others', Waypoints, othersWords(bot))}
      </Group>
      <Group name="In Mesa">
        {row('notices', bot.muted ? BellOff : Bell, noticesWords(bot))}
        <SessionsRow work={work} draft={draft} />
      </Group>
      {draft.refused && <ErrorLine>{draft.refused}</ErrorLine>}
      <ul className="border-t pt-3">
        <li>
          <HomeRow
            mark={<Trash2 aria-hidden />}
            title={`Remove ${botLabel(bot.name)}`}
            className="text-destructive"
            onClick={() => bots.openDialog({ kind: 'remove', name: bot.name })}
          />
        </li>
      </ul>
    </div>
  );
}

/** What it may do with the other bots. */
const othersWords = ({ overview, passTo }: BotDetail) =>
  [overview && 'Sees how they stand', passTo.length > 0 && `may ask ${passTo.length}`]
    .filter(Boolean)
    .join(', ') || 'Nothing';

const workersWords = ({ usesWorkers, maxWorkers }: BotDetail) => {
  if (!usesWorkers) return 'Does code itself';
  return maxWorkers ? `Up to ${maxWorkers} at once` : 'No limit';
};

const Group = ({ name, children }: { name: string; children: ReactNode }) => (
  <section aria-label={name}>
    <SectionLabel>{name}</SectionLabel>
    <ul>{children}</ul>
  </section>
);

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
  CircleDollarSign,
  Folder,
  GitBranch,
  GraduationCap,
  List,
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
import { useCommand } from '@/lib/calls/useCommand';
import { advisorsOf, isAdvisor, modeLabels } from '../../advisor/advisors';
import { BotAvatar } from '../../avatar/BotAvatar';
import { botLabel } from '../../botName';
import { MODES } from '../../edit/modes';
import type { Bots } from '../../useBots';
import { peopleWords } from '../connectors/placeWords';
import { HomeRow, RowValue } from '../home/HomeRow';
import { wakes } from '../runWords';
import { PAGE_TITLES, type SettingsPage } from './pages';

/** Every setting of a bot with what it is now, in groups; each opens its page. */
export function SettingsList({
  bots,
  detail: bot,
  onPage,
}: {
  bots: Bots;
  detail: BotDetail;
  onPage: (page: SettingsPage) => void;
}) {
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
        {row(
          'budget',
          CircleDollarSign,
          bot.budgetUsdPerWeek ? `$${bot.budgetUsdPerWeek} a week` : 'None',
        )}
        {isAdvisor(bot)
          ? row('advisor', GraduationCap, bot.advisorMode ? modeLabels[bot.advisorMode] : 'Advises')
          : (bot.advisor || advisorsOf(bots.bots).length > 0) &&
            row('advisor', GraduationCap, bot.advisor ? botLabel(bot.advisor) : 'Nobody')}
        {row(
          'memory',
          Brain,
          bot.memory.length === 1 ? '1 line' : `${bot.memory.length || 'No'} lines`,
        )}
        {row('branch', GitBranch, bot.branchPrefix || 'None')}
        {row('sessions', List, bot.showInSessions ? 'Shown' : 'Not shown')}
      </Group>
      <Group name="Schedule">
        {row('schedule', CalendarClock, on ? `${on} on` : 'Nothing on')}
      </Group>
      <Group name="Access">
        {row('connectors', Plug, places.join(', ') || 'None yet')}
        {row(
          'askers',
          UserRoundCheck,
          peopleWords({
            askers: [...asks.askers, ...(slack?.connected && slack.asks ? slack.askers : [])],
          }),
        )}
        {row('others', Waypoints, othersWords(bot))}
        {row('apps', Blocks, bot.appsOff?.length ? 'Some off' : 'All on')}
        {row('skills', Wrench, bot.skills.join(', ') || 'None')}
      </Group>
      <Group name="Notifications">
        {row('notifications', bot.muted ? BellOff : Bell, bot.muted ? 'Muted' : 'On')}
      </Group>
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

import type { BotTeam } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { commandWith } from '../spec';

/** What the person chose of a new team; roles and names as `mesa bots team create` takes them. */
export type NewTeam = {
  name: string;
  kind: 'dev' | 'small';
  /** `GENERAL_PROJECT` for a team on any project. */
  project: string;
  without: readonly string[];
  names: Readonly<Record<string, string>>;
  /** What was picked for a role to run on; one without runs on the default agent. */
  agents: Readonly<Record<string, { agent: string; model: string }>>;
  budget: number;
  shared: boolean;
};

const pairs = (of: Readonly<Record<string, string>>) =>
  Object.entries(of)
    .map(([role, value]) => `${role}=${value}`)
    .join(',');

const mapped = <T>(of: Readonly<Record<string, T>>, to: (value: T) => string) =>
  Object.fromEntries(Object.entries(of).map(([role, value]) => [role, to(value)]));

const create = (team: NewTeam, ...more: readonly string[]) => [
  'bots',
  'team',
  'create',
  ...(team.project === GENERAL_PROJECT ? [] : [`--project=${team.project}`]),
  `--kind=${team.kind}`,
  `--budget=${team.budget}`,
  ...(team.shared ? ['--shared'] : []),
  `--without=${team.without.join(',')}`,
  `--names=${pairs(team.names)}`,
  `--agents=${pairs(mapped(team.agents, ({ agent, model }) => (model ? `${agent}:${model}` : agent)))}`,
  ...more,
  '--',
  team.name,
];

/** A lead, a developer and others with their group, made and removed in one step. */
export const botTeamCommands = {
  /** What it would be; nothing is made. */
  'bots.teamPlan': commandWith<NewTeam, BotTeam>((team) => create(team, '--dry-run')),
  'bots.teamCreate': commandWith<NewTeam, BotTeam>((team) => create(team)),
  /** Its sessions are stopped first; the notes of its bots stay. */
  'bots.teamRemove': commandWith<{ id: string }, { bots: string[]; warning?: string }>(({ id }) => [
    'bots',
    'team',
    'remove',
    '--stop',
    '--',
    id,
  ]),
};

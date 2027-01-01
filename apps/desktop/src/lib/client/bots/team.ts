import type { BotTeam } from '@mesa/core';
import { commandWith } from '../spec';

/** What the person chose of a new team; roles and names as `mesa bots team create` takes them. */
export type NewTeam = {
  name: string;
  kind: 'dev' | 'small';
  project: string;
  without: readonly string[];
  names: Readonly<Record<string, string>>;
  budget: number;
  shared: boolean;
};

const create = (team: NewTeam, ...more: readonly string[]) => [
  'bots',
  'team',
  'create',
  `--project=${team.project}`,
  `--kind=${team.kind}`,
  `--budget=${team.budget}`,
  ...(team.shared ? ['--shared'] : []),
  `--without=${team.without.join(',')}`,
  `--names=${Object.entries(team.names)
    .map(([role, name]) => `${role}=${name}`)
    .join(',')}`,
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

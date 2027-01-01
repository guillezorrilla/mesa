import type { BotGroup, GroupDetail, GroupRow } from '@mesa/core';
import { command, commandWith } from '../spec';

const groups = ['bots', 'groups'] as const;

/** The groups of bots, each a chat of the person with a few of them (ADR-0068). */
export const botGroupCommands = {
  'bots.groups': command<{ groups: GroupRow[] }>(...groups),
  'bots.groupShow': commandWith<{ id: string }, GroupDetail>(({ id }) => [
    ...groups,
    'show',
    '--',
    id,
  ]),
  'bots.groupCreate': commandWith<
    { name: string; members: readonly string[]; lead: string; rules: string },
    BotGroup
  >(({ name, members, lead, rules }) => [
    ...groups,
    'create',
    `--members=${members.join(',')}`,
    `--lead=${lead}`,
    `--rules=${rules}`,
    '--',
    name,
  ]),
  'bots.groupSet': commandWith<
    { id: string; key: 'name' | 'lead' | 'members' | 'rules' | 'budget'; value: string },
    BotGroup
  >(({ id, key, value }) => [...groups, 'set', '--', id, key, value]),
  /** To its lead without `to`, which is a bot's name or everyone. */
  'bots.groupPost': commandWith<{ id: string; text: string; to?: string }, { group: string }>(
    ({ id, text, to }) => [...groups, 'post', ...(to ? [`--to=${to}`] : []), '--', id, text],
  ),
  'bots.groupStop': commandWith<{ id: string }, { stopped: number; warning?: string }>(({ id }) => [
    ...groups,
    'stop',
    '--',
    id,
  ]),
  'bots.groupRemove': commandWith<{ id: string }, { removed: true; warning?: string }>(({ id }) => [
    ...groups,
    'remove',
    '--',
    id,
  ]),
};

import type { BotGroup, GroupDetail, GroupRow } from '@mesa/core';
import { command, commandWith } from '../spec';

const groups = ['bots', 'groups'] as const;

/** The groups of bots, each a chat of the person with a few of them (ADR-0068). */
export const botGroupCommands = {
  'bots.groups': command<{ groups: GroupRow[] }>(...groups),
  /** `id` is a group's, or one of its chats'. */
  'bots.groupShow': commandWith<{ id: string; count?: number }, GroupDetail>(({ id, count }) => [
    ...groups,
    'show',
    ...(count ? [`--count=${count}`] : []),
    '--',
    id,
  ]),
  /** A new chat in the group, which is then the one it is a look at. */
  'bots.groupChat': commandWith<{ id: string }, BotGroup>(({ id }) => [
    ...groups,
    'chat',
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
    {
      id: string;
      key: 'name' | 'lead' | 'members' | 'rules' | 'budget' | 'replies';
      value: string;
    },
    BotGroup
  >(({ id, key, value }) => [...groups, 'set', '--', id, key, value]),
  /** To whom its `replies` says without `to`, which are bots' names or everyone. */
  'bots.groupPost': commandWith<
    { id: string; text: string; to: readonly string[] },
    { group: string }
  >(({ id, text, to }) => [
    ...groups,
    'post',
    ...(to.length ? [`--to=${to.join(',')}`] : []),
    '--',
    id,
    text,
  ]),
  /** Every turn of the chat, or those of `bot` alone. */
  'bots.groupStop': commandWith<
    { id: string; bot?: string },
    { stopped: number; warning?: string }
  >(({ id, bot }) => [...groups, 'stop', ...(bot ? [`--bot=${bot}`] : []), '--', id]),
  'bots.groupRemove': commandWith<{ id: string }, { removed: true; warning?: string }>(({ id }) => [
    ...groups,
    'remove',
    '--',
    id,
  ]),
};

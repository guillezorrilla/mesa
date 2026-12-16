import type { Bot, BotAvatars, BotCheck, BotDetail, SessionRecord } from '@mesa/core';
import { command, commandWith, type Recorded } from './spec';

/** A bot's fields as `mesa bots set` takes them: its words, an empty one clearing the field. */
export type BotChange = readonly (readonly [key: string, value: string])[];
const pairs = (change: BotChange) => change.flat();

/** The bots' commands: their records, their settings, and the chat with one. */
export const botsCommands = {
  'bots.list': command<Bot[]>('bots', 'list'),
  'bots.show': commandWith<{ name: string }, BotDetail>(({ name }) => ['bots', 'show', '--', name]),
  /** The avatars, and the one a new bot of `name` gets. */
  'bots.avatars': commandWith<{ name: string }, BotAvatars>(({ name }) => [
    'bots',
    'avatars',
    `--for=${name}`,
  ]),
  'bots.create': commandWith<
    {
      name: string;
      purpose: string;
      avatar?: string;
      project?: string;
      agent?: string;
      model?: string;
    },
    Recorded<BotDetail>
  >(({ name, purpose, avatar, project, agent, model }) => [
    'bots',
    'create',
    `--purpose=${purpose}`,
    ...(avatar ? [`--avatar=${avatar}`] : []),
    ...(project ? [`--project=${project}`] : []),
    ...(agent ? [`--agent=${agent}`] : []),
    ...(model ? [`--model=${model}`] : []),
    '--',
    name,
  ]),
  /** When each change would apply and which need the person's yes; changes nothing. */
  'bots.check': commandWith<{ name: string; change: BotChange }, BotCheck>(({ name, change }) => [
    'bots',
    'set',
    '--check',
    '--',
    name,
    ...pairs(change),
  ]),
  /** `widen` is the person's yes to a change that lets the bot do more unasked. */
  'bots.set': commandWith<
    { name: string; change: BotChange; widen?: boolean },
    Recorded<BotDetail & Pick<BotCheck, 'changes'>>
  >(({ name, change, widen }) => [
    'bots',
    'set',
    ...(widen ? ['--widen'] : []),
    '--',
    name,
    ...pairs(change),
  ]),
  /** Stops its sessions first. */
  'bots.remove': commandWith<{ name: string }, { note: string; warning?: string }>(({ name }) => [
    'bots',
    'remove',
    '--stop',
    '--',
    name,
  ]),
  /** Its Home session, started or woken when it is not running. */
  'bots.chat': commandWith<
    { name: string },
    Recorded<SessionRecord & { home: 'open' | 'woke' | 'started' }>
  >(({ name }) => ['bots', 'chat', '--', name]),
};

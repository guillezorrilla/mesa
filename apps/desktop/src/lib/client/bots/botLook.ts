import type { BotLook, LookEvery, LookSuggestion } from '@mesa/core';
import { commandWith, type Recorded } from '../spec';

type Suggestion = { name: string; id: string };

/** What a bot suggests after it looked around, and what the person does with it. */
export const botLookCommands = {
  'bots.look': commandWith<{ name: string }, BotLook>(({ name }) => ['bots', 'look', '--', name]),
  'bots.lookSchedule': commandWith<
    { name: string; every: LookEvery; weekdays?: boolean; focus?: string },
    Recorded<BotLook>
  >(({ name, every, weekdays, focus }) => [
    'bots',
    'look',
    'schedule',
    ...(weekdays === undefined ? [] : [`--weekdays=${weekdays ? 'on' : 'off'}`]),
    ...(focus === undefined ? [] : [`--focus=${focus}`]),
    '--',
    name,
    every,
  ]),
  /** Resolves once the bot's agent has answered, which takes a minute. */
  'bots.lookNow': commandWith<{ name: string }, Recorded<BotLook>>(({ name }) => [
    'bots',
    'look',
    'now',
    '--',
    name,
  ]),
  'bots.lookStart': commandWith<Suggestion, LookSuggestion>(({ name, id }) => [
    'bots',
    'look',
    'start',
    '--',
    name,
    id,
  ]),
  'bots.lookDismiss': commandWith<Suggestion, BotLook>(({ name, id }) => [
    'bots',
    'look',
    'dismiss',
    '--',
    name,
    id,
  ]),
};

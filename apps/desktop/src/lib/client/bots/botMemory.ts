import type { BotMemory, MemoryEvery } from '@mesa/core';
import { commandWith, type Recorded } from '../spec';

/** A line by its number, and by its words, so another that stands there now is left alone. */
type Line = { name: string; number: number; was: string };

/** What the person does with a bot's memory. */
export const botMemoryCommands = {
  'bots.memory': commandWith<{ name: string }, BotMemory>(({ name }) => [
    'bots',
    'memory',
    '--',
    name,
  ]),
  'bots.remember': commandWith<{ name: string; text: string }, Recorded<{ line: number }>>(
    ({ name, text }) => ['bots', 'remember', '--', name, text],
  ),
  'bots.forget': commandWith<Line, Recorded<{ line: number; change: string }>>(
    ({ name, number, was }) => ['bots', 'forget', `--was=${was}`, '--', name, String(number)],
  ),
  'bots.memoryEdit': commandWith<Line & { text: string }, Recorded<BotMemory>>(
    ({ name, number, was, text }) => [
      'bots',
      'memory',
      'edit',
      `--was=${was}`,
      '--',
      name,
      String(number),
      text,
    ],
  ),
  /** Undoes the change `id`, else the newest. */
  'bots.memoryUndo': commandWith<{ name: string; id?: string }, Recorded<BotMemory>>(
    ({ name, id }) => ['bots', 'memory', 'undo', '--', name, ...(id ? [id] : [])],
  ),
  'bots.memoryUpkeep': commandWith<{ name: string; every: MemoryEvery }, Recorded<BotMemory>>(
    ({ name, every }) => ['bots', 'memory', 'upkeep', '--', name, every],
  ),
  /** Resolves once the bot's agent has answered, which takes a minute. */
  'bots.memoryTidy': commandWith<{ name: string }, Recorded<BotMemory>>(({ name }) => [
    'bots',
    'memory',
    'tidy',
    '--',
    name,
  ]),
};

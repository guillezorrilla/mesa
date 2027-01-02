import type { BotApps } from '@mesa/core';
import { commandWith } from '../spec';

/** The apps of a bot's agent, and which of them the bot may use. */
export const botAppsCommands = {
  'bots.apps': commandWith<{ name: string }, BotApps>(({ name }) => ['bots', 'apps', '--', name]),
  /** Turns each of `apps` on or off. */
  'bots.app': commandWith<{ name: string; apps: readonly string[]; on: boolean }, BotApps>(
    ({ name, apps, on }) => [
      'bots',
      'apps',
      ...apps.map((app) => `--${on ? 'on' : 'off'}=${app}`),
      '--',
      name,
    ],
  ),
};

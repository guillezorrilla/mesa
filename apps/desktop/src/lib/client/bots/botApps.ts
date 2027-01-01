import type { BotApps } from '@mesa/core';
import { commandWith } from '../spec';

/** The apps of a bot's agent, and which of them the bot may use. */
export const botAppsCommands = {
  'bots.apps': commandWith<{ name: string }, BotApps>(({ name }) => ['bots', 'apps', '--', name]),
  'bots.app': commandWith<{ name: string; app: string; on: boolean }, BotApps>(
    ({ name, app, on }) => ['bots', 'apps', `--${on ? 'on' : 'off'}=${app}`, '--', name],
  ),
};

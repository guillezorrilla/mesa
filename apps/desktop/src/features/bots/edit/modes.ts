import type { BotMode } from '@mesa/core';

/** What a bot may do unasked: each mode, its name and what it means, the one that asks most first. */
export const MODES: readonly (readonly [BotMode, string, string])[] = [
  ['ask', 'Ask first', 'Asks you before it changes a file or runs a command.'],
  [
    'read',
    'Read only',
    'Reads your projects and all your tickets without asking; refuses the rest.',
  ],
  ['edits', 'Edit files', 'Edits files without asking; asks before it runs a command.'],
  ['trust', 'Trust', 'Works without asking you.'],
];

/** What a wider mode lets `bot` do: the warning's title and text. */
export const widened = (bot: string, mode: BotMode): [string, string] => {
  switch (mode) {
    case 'read':
      return [
        `${bot} will answer without asking you`,
        'It reads your projects, all tickets in the trackers you connected and the apps it can use, and answers whoever you let ask it, in Slack too, without your yes to each answer. It cannot change files or run programs.',
      ];
    case 'edits':
      return [
        `${bot} and its workers will edit files without asking you`,
        'They still ask before they run a command.',
      ];
    default:
      return [
        `${bot} and its workers will stop asking you`,
        "They can edit files, run commands and push to their own branches in any of your projects. The agent's own review can still stop a step.",
      ];
  }
};

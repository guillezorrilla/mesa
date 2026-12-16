import type { BotMode } from '@mesa/core';

/** What a bot may do unasked: each mode, its name and what it means, the one that asks most first. */
export const MODES: readonly (readonly [BotMode, string, string])[] = [
  ['ask', 'Ask first', 'Asks you before it changes a file or runs a command.'],
  ['edits', 'Edit files', 'Edits files without asking; asks before it runs a command.'],
  ['trust', 'Trust', 'Works without asking you.'],
];

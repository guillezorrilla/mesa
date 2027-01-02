import type { ChatsClosed, FoundChats, HandedWork } from '@mesa/core';
import { commandWith } from '../spec';

/** The separate chats with a bot: found, started, given work, and closed. */
export const botChatsCommands = {
  /** Its chats and workers with each of these words, in their title or in what was said. */
  'bots.chatsFind': commandWith<{ name: string; search: string }, FoundChats>(
    ({ name, search }) => ['bots', 'chats', `--search=${search}`, '--', name],
  ),
  /** Another chat with it, for one job, given its first message. */
  'bots.chatStart': commandWith<
    { name: string; text: string; title?: string; yes?: boolean },
    { session: string; title: string; warning?: string }
  >(({ name, text, title, yes }) => [
    'bots',
    'chats',
    'start',
    ...(title ? [`--title=${title}`] : []),
    ...(yes ? ['--yes'] : []),
    '--',
    name,
    text,
  ]),
  /** What it would get with a session or a worktree, and what would stop. */
  'bots.sendPreview': commandWith<{ name: string; task: string }, HandedWork>(({ name, task }) => [
    'bots',
    'send',
    '--preview',
    '--',
    name,
    task,
  ]),
  /**
   * Another chat with it, given a ticket by its id, a pull request by its URL, or a session, whose work
   * goes on there; `stop` names those that work.
   */
  'bots.send': commandWith<
    {
      name: string;
      task: string;
      site?: string;
      note?: string;
      yes?: boolean;
      stop?: readonly string[];
    },
    { session: string; title: string; warning?: string }
  >(({ name, task, site, note, yes, stop }) => [
    'bots',
    'send',
    ...(stop?.length ? [`--stop=${stop.join(',')}`] : []),
    ...(site ? [`--site=${site}`] : []),
    ...(note ? [`--note=${note}`] : []),
    ...(yes ? ['--yes'] : []),
    '--',
    name,
    task,
  ]),
  /** A separate chat closed, its history kept. */
  'bots.chatClose': commandWith<{ id: string }, { session: string }>(({ id }) => [
    'bots',
    'chats',
    'close',
    '--',
    id,
  ]),
  /** Several at once, each on its own: closed, or why it stays open. */
  'bots.chatsClose': commandWith<{ ids: readonly string[] }, ChatsClosed>(({ ids }) => [
    'bots',
    'chats',
    'close',
    '--',
    ...ids,
  ]),
};

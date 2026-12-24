import type { Attached, SessionLog } from '@mesa/core';
import { commandWith } from '../spec';

/** What a session's terminal shows, its size, and opening it in the user's terminal app. */
export const terminalCommands = {
  'sessions.logs': commandWith<{ id: string; tail: number }, SessionLog>(({ id, tail }) => [
    'logs',
    '--tail',
    String(tail),
    '--',
    id,
  ]),
  /** What its terminal has shown; `mouse` says a full-screen program in it has the mouse. */
  'sessions.scrollback': commandWith<
    { id: string; lines?: number; plain?: boolean },
    { session: string; text: string; columns: number; mouse: boolean }
  >(({ id, lines, plain }) => [
    'scrollback',
    ...(lines ? ['--lines', String(lines)] : []),
    ...(plain ? ['--plain'] : []),
    '--',
    id,
  ]),
  'sessions.resize': commandWith<
    { id: string; cols: number; rows: number },
    { session: string; target: string; cols: number; rows: number }
  >(({ id, cols, rows }) => ['resize', '--', id, String(cols), String(rows)]),
  // The user's terminal app (terminal.app); the app's own terminal runs `attach --print`'s argv.
  'sessions.attach': commandWith<{ id: string }, Attached>(({ id }) => [
    'attach',
    '--app',
    '--',
    id,
  ]),
};

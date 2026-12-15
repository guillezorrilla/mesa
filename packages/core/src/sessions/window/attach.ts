import type { TerminalApp } from '../../profile/config.js';

// The board's "open its terminal" action in v1 (ADR-0003 amendment): the session's tmux window in
// this terminal, or in the user's terminal app.

/** What `mesa attach --json` prints: the tmux target, and the app it opened in (null: here). */
export type Attached = { opened: true; target: string; app: TerminalApp | null };

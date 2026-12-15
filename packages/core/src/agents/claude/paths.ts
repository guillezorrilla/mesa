import { join } from 'node:path';
import type { Env } from '../../lib/process.js';

// Where Claude Code keeps its files under a home directory: the one module that knows them.

/** Claude Code's config folder: `CLAUDE_CONFIG_DIR` when `env` sets it, else `~/.claude`. */
export const claudeHome = (home: string, env: Env) =>
  env.CLAUDE_CONFIG_DIR || join(home, '.claude');

/**
 * Its user settings, where Mesa's hooks go (ADR-0003); under CLAUDE_CONFIG_DIR when `env` sets it,
 * as Claude reads them there.
 */
export const claudeSettings = (home: string, env: Env) =>
  join(claudeHome(home, env), 'settings.json');

/**
 * Every session's transcript, under its config folder: `<folder>/<agent session id>.jsonl`, one
 * folder per working folder.
 */
export const claudeTranscripts = (home: string, env: Env) =>
  join(claudeHome(home, env), 'projects');

/**
 * Each live Claude Code process's state, `<pid>.json`: among it the session's `name`, and
 * `nameSource`, `user` for a /rename and `derived` for the one Claude Code makes from its folder.
 */
export const claudeLiveSessions = (home: string, env: Env) =>
  join(claudeHome(home, env), 'sessions');

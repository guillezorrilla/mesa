import { join } from 'node:path';
import type { Env } from '../../lib/process.js';

// Where Claude Code keeps its files under a home directory: the one module that knows them.

/** Claude Code's config folder: `CLAUDE_CONFIG_DIR` when `env` sets it, else `~/.claude`. */
export const claudeHome = (home: string, env: Env) =>
  env.CLAUDE_CONFIG_DIR || join(home, '.claude');

/**
 * Every session's transcript, under its config folder: `<folder>/<agent session id>.jsonl`, one
 * folder per working folder.
 */
export const claudeTranscripts = (home: string, env: Env) =>
  join(claudeHome(home, env), 'projects');

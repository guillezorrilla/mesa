import { join } from 'node:path';
import type { Env } from '../../lib/process.js';

// Where Codex keeps its files: the one module that knows them (docs/spikes/codex.md).

/** Codex's home: `CODEX_HOME` from the environment codex runs with, else `~/.codex`. */
export const codexHome = (home: string, env: Env) => env.CODEX_HOME || join(home, '.codex');

/** Every thread's rollout, `<local YYYY>/<MM>/<DD>/rollout-<local time>-<thread id>.jsonl`. */
export const codexSessions = (codexHome: string) => join(codexHome, 'sessions');

/** Each thread's name as Codex shows it, one JSONL line per rename: `{id, thread_name, updated_at}`. */
export const codexSessionIndex = (codexHome: string) => join(codexHome, 'session_index.jsonl');

/** Mesa's rules file, allowing its commands (agents/mesa-commands.ts), beside the user's own. */
export const codexMesaRules = (home: string) => join(home, 'rules', 'mesa.rules');

/** User hook definitions and the config where Codex records their trust. */
export const codexHooks = (home: string) => join(home, 'hooks.json');
export const codexConfig = (home: string) => join(home, 'config.toml');

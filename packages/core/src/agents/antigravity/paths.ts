import { join } from 'node:path';

// Where Antigravity keeps its files: the one module that knows them.

/** Its home, `~/.gemini`, with its `config` folder and its CLI's `antigravity-cli` folder. */
const antigravityHome = (home: string) => join(home, '.gemini');
const antigravityConfig = (home: string) => join(antigravityHome(home), 'config');
const antigravityCli = (home: string) => join(antigravityHome(home), 'antigravity-cli');

/** Its global MCP config, and the CLI settings that hold its allow rules (ADR-0012). */
export const antigravityMcpConfig = (home: string) =>
  join(antigravityConfig(home), 'mcp_config.json');
export const antigravityCliSettings = (home: string) => join(antigravityCli(home), 'settings.json');

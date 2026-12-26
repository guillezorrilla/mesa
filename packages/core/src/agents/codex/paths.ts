import { join } from 'node:path';

/** Mesa's rules file, allowing its commands (agents/mesa-commands.ts), beside the user's own. */
export const codexMesaRules = (home: string) => join(home, 'rules', 'mesa.rules');

/** User hook definitions and the config where Codex records their trust. */
export const codexHooks = (home: string) => join(home, 'hooks.json');
export const codexConfig = (home: string) => join(home, 'config.toml');

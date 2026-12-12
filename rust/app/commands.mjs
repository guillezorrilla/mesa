// Writes rust/app/commands.json: the CLI's command table as data (names, arguments, flags,
// examples; never handlers), with the version and global flags, for the Rust `mesa` to embed
// while packages/cli still owns the table. Run after `pnpm --filter @mesa/cli build`; CI fails
// when the committed file differs.
import { readFileSync, writeFileSync } from 'node:fs';

const cli = new URL('../../packages/cli/', import.meta.url);
const { COMMANDS } = await import(new URL('dist/commands/index.js', cli).href);
const { GLOBAL_FLAGS, RENAMED } = await import(new URL('dist/command.js', cli).href);
const { version } = JSON.parse(readFileSync(new URL('package.json', cli), 'utf8'));
// JSON drops each command's functions (run, serves, ownProcess).
const table = { version, globals: GLOBAL_FLAGS, renamed: RENAMED, commands: COMMANDS };
writeFileSync(new URL('commands.json', import.meta.url), `${JSON.stringify(table, null, 2)}\n`);

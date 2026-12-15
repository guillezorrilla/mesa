import { expect, test } from 'vitest';
import { NATIVE_LAUNCH as NATIVE } from '../../testing/index.js';
import { AGENTS } from '../agents.js';

const THREAD = '11111111-2222-4333-8444-555555555555';

test('codex mounts no Mesa server on start, resume, fork or exec', () => {
  for (const command of [
    AGENTS.codex.start(NATIVE, 'review'),
    AGENTS.codex.resume(THREAD, '/src', NATIVE),
    AGENTS.codex.fork(THREAD, '/src', NATIVE),
    AGENTS.codex.headless.command(
      undefined,
      '$tide',
      { permissionMode: 'default', allowedTools: [] },
      '/src',
    ),
  ])
    expect(command).not.toContain('mcp_servers');
});

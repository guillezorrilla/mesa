import { expect, test } from 'vitest';
import { CLAUDE_MESA, NATIVE_LAUNCH as NATIVE } from '../../testing/index.js';
import { AGENTS } from '../agents.js';

const ID = '360ed2a1-f255-4c2a-8f30-ba7b6ea349f5';

test("every launch pre-approves the mesa commands, the Decision model's too, and mounts no server", () => {
  // The goal stays the prompt, after the `=` form; no --strict-mcp-config drops the user's servers.
  const start = AGENTS.claude.start(ID, NATIVE, 'Map the tides');
  expect(start).toBe(`claude --session-id ${ID} ${CLAUDE_MESA} 'Map the tides'`);
  expect(start).toContain('Bash(mesa decisions evaluate:*)');
  expect(AGENTS.claude.resume(ID, '/src', NATIVE)).toBe(`claude --resume ${ID} ${CLAUDE_MESA}`);
  const headless = AGENTS.claude.headless.command(
    ID,
    '/tide',
    { permissionMode: 'default', allowedTools: ['Read'] },
    '/src',
  );
  expect(headless).toMatch(/'Bash\(mesa vault save:\*\)' 'Read'$/);
  for (const command of [start, headless]) {
    expect(command).not.toContain('--mcp-config');
    expect(command).not.toContain('strict-mcp-config');
  }
});

/** What goalPreparing reads: the profile's Decision model, and this mesa. */

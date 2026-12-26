import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

const capability = JSON.parse(
  readFileSync(new URL('../../src-tauri/capabilities/default.json', import.meta.url), 'utf8'),
) as { permissions: string[] };

// useCloseGuard's lifecycle.close() is getCurrentWindow().close(), which then destroys the window: core:default allows neither.
test('the main window may close and destroy itself, so quitting works', () => {
  expect(capability.permissions).toEqual(
    expect.arrayContaining(['core:window:allow-close', 'core:window:allow-destroy']),
  );
});

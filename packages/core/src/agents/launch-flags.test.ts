import { describe, expect, it } from 'vitest';
import { NATIVE_LAUNCH } from '../testing/index.js';
import { codexServerOverrides } from './launch-flags.js';

describe('codexServerOverrides', () => {
  const native = NATIVE_LAUNCH;
  it("gives codex app-server the TUI's policy, sandbox, model and effort as -c values", () => {
    expect(codexServerOverrides(native)).toEqual([]);
    expect(
      codexServerOverrides(
        {
          ...native,
          codex: { approvalPolicy: 'on-request', sandbox: 'read-only' },
          model: 'gpt-x',
          effort: 'low',
        },
        ['/w/other'],
      ),
    ).toEqual([
      'approval_policy="on-request"',
      'sandbox_mode="workspace-write"',
      'sandbox_workspace_write.writable_roots=["/w/other"]',
      'model="gpt-x"',
      'model_reasoning_effort="low"',
    ]);
    expect(
      codexServerOverrides({ ...native, codex: { bypass: true, approvalPolicy: 'on-request' } }),
    ).toEqual(['approval_policy="never"', 'sandbox_mode="danger-full-access"']);
  });
});

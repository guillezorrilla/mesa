import type { AuditStatus } from '@mesa/core';
import { command, commandWithStdin } from '../spec';

/** The company's Audit log (CONTEXT.md). */
export const auditCommands = {
  'audit.status': command<AuditStatus>('audit', 'status'),
  /** Keeps the key of the company's place for it in the Keychain. */
  'audit.key': commandWithStdin<{ key: string }, unknown>(
    () => ['audit', 'key'],
    ({ key }) => key,
  ),
  /** Lets the records that came with moved projects into it. */
  'audit.include': command<{ included: number }>('audit', 'include', '--yes'),
};

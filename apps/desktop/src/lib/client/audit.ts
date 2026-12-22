import type { AuditStatus } from '@mesa/core';
import { command } from './spec';

/** The company's Audit log (CONTEXT.md). */
export const auditCommands = {
  'audit.status': command<AuditStatus>('audit', 'status'),
  /** Lets the records that came with moved projects into it. */
  'audit.include': command<{ included: number }>('audit', 'include', '--yes'),
};

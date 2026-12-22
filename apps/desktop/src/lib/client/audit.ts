import type { AuditStatus } from '@mesa/core';
import { command } from './spec';

/** The company's Audit log (CONTEXT.md). */
export const auditCommands = {
  'audit.status': command<AuditStatus>('audit', 'status'),
};

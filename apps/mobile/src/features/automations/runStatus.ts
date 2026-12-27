import type { PhoneAutomation } from '@mesa/core/phone';

export const STATUS: Record<PhoneAutomation['runs'][number]['status'], string> = {
  pending: 'Approval needed',
  queued: 'Queued',
  running: 'Running',
  done: 'Done',
  failed: 'Failed',
  cancelled: 'Cancelled',
  skipped: 'Skipped',
};

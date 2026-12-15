import type { Recorded } from '../../receipts/recorder.js';
import type { SessionRecord } from '../record/record.js';
import type { Sent } from './send.js';

export type SavedReview = Extract<SessionRecord['events'][number], { type: 'review' }>;
export type ReviewDelivery = {
  id: string;
  target: string;
  status: 'delivered' | 'failed' | 'uncertain';
  already?: boolean;
  sent?: Sent;
  receipt?: Recorded<Sent>['receipt'];
  warning?: string;
  reason?: string;
};

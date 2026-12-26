import type { IdleDelivery } from '../sessions/input/idle-delivery.js';
import type { ChildReport, PendingReport, Question } from './reports.js';

/** What `mesa reports` lists: whether delivery is on, the pending reports and open questions. */
export type ReportList = { enabled: boolean; reports: PendingReport[]; questions: Question[] };

/** One parent's share of a delivery pass, with the ids of the reports it typed, or held. */
export type ReportDelivery = IdleDelivery & { reports: string[] };

/** A delivery pass: each parent's share, and the reports still held (heldUntil), left pending. */
export type ReportsDelivered = { deliveries: ReportDelivery[]; held: PendingReport[] };

/** A worker's newest explicit report as `mesa show` gives it (`report`). */
export type KeptReport = Pick<ChildReport, 'kind' | 'outcome' | 'at' | 'files' | 'details'> & {
  message: string;
};

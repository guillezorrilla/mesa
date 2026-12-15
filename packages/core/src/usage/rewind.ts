import type { RecordKind } from '../receipts/policy.js';
import type { SessionRecord } from '../sessions/record/record.js';
import type { SessionState } from '../sessions/record/states.js';
import type { UsageTotals } from './records.js';

/** The week `mesa usage rewind` answers: its receipts' notes, the sessions that ended, and usage. */
export type WeeklyRewind = {
  from: string;
  through: string;
  timezone: string;
  notes: { id: string; kind: RecordKind; at: string; summary: string; path: string }[];
  sessions: {
    id: string;
    name: string;
    project: string;
    agent: SessionRecord['agent'];
    endedAt: string;
    state: SessionState;
  }[];
  usage: UsageTotals;
  missing: string[];
};

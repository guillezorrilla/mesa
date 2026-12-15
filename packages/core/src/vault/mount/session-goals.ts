import type { SessionRecord } from '../../sessions/record/record.js';

export type SessionGoal = {
  id: string;
  agent: SessionRecord['agent'];
  /** ISO times of its start and, once it is over, its end. */
  started: string;
  ended?: string;
  /** Its goal, at most 300 characters; none when it was started without one. */
  goal?: string;
  /** Its summary note, `wiki/sessions/<id>.md`, when the vault has one. */
  summary?: string;
};

import type { Recorded } from '../../receipts/recorder.js';
import type { SessionState } from '../record/states.js';

/** One session's share of a delivery pass. */
export type IdleDelivery = {
  session: string;
  /**
   * `delivered`: typed, once. `waiting`: the session is not idle, so it waits for the next pass.
   * `failed`: refused before anything was typed, so it waits too. `blocked`: the guardrail
   * refused it, and `uncertain`: the send broke mid-way; neither is sent again.
   */
  status: 'delivered' | 'waiting' | 'failed' | 'blocked' | 'uncertain';
  /** The session's state as the board placed it, with Faro's confidence. */
  state: SessionState;
  confidence: number;
  receipt?: Recorded<unknown>['receipt'];
  reason?: string;
  warning?: string;
};

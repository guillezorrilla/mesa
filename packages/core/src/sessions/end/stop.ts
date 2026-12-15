/**
 * How a stop went: the agent quit when asked (or had exited), was killed (forced, or still running
 * after the wait), its window was already gone, the session was queued and never starts now, or
 * it had already been stopped.
 */
export type StopOutcome = 'exited' | 'killed' | 'gone' | 'cancelled' | 'already-ended';

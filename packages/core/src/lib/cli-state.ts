/**
 * Whether a signed-in CLI (gh, twg) can act on this machine: found, and logged in. A reported
 * state, never a thrown error, so a missing or logged-out CLI invents no facts.
 */
export type CliState =
  | { state: 'ready'; version: string }
  | { state: 'missing' }
  | { state: 'unauthenticated'; version: string }
  | { state: 'unavailable'; reason: 'failed' | 'timeout' };

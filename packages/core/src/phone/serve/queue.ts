import type { QueuedMessage } from '../protocol/steer.js';

/** A queued message as `mesa queue list` prints it: its session, and who queued it. */
export type QueuedEntry = QueuedMessage & { session: string; from: 'phone' | 'terminal' };

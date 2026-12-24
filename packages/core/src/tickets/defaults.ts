import type { TicketStart } from './ticket-start.js';

/** A project's defaults for a session started from a ticket (CONTEXT.md, Ticket start); the start chooser shows `progress` and `start`, to change for one session. */
export type TicketDefaults = {
  /** Write notes before the session starts. */
  notes: boolean;
  /** Assign the ticket to the person when it is someone else's or no one's. */
  assign: boolean;
  /** Move the ticket, while still to do, to its tracker's first in-progress status. */
  progress: boolean;
  /** Start in a new worktree on a branch named after the ticket, or in the main checkout. */
  start: 'worktree' | 'checkout';
  /** The Ticket start its session begins with. */
  kind: TicketStart;
};

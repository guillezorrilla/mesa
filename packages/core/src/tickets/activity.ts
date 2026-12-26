import type { ProviderId } from './providers.js';

// What `mesa tickets activity` prints.

/** One thing that changed on a ticket. */
export type TicketChange = {
  id: string;
  /** When, ISO 8601. */
  at: string;
  /** Who, by name; null when the tracker does not tell (ClickUp), and `text` stands alone. */
  by: string | null;
  kind: 'status' | 'assignee' | 'priority' | 'labels' | 'sprint' | 'title' | 'link' | 'other';
  /** The values it went between, where the change has them. */
  from: string | null;
  to: string | null;
  /** What was done, read after the name: moved it from To Do to In Review. */
  text: string;
  /** What `text` ends in: a pull request, an issue or a document. */
  link?: { title: string; url: string };
};

/** A page of a ticket's changes, newest first, in one shape for every tracker. */
export type TicketActivity = {
  key: string;
  id: string;
  provider: ProviderId;
  changes: TicketChange[];
  /** Reads the older ones; null when there are none. */
  next: string | null;
  /** What the tracker does not tell. */
  note?: string;
};

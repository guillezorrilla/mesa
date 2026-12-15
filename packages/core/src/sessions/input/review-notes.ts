import { z } from 'zod';
import type { ReviewDelivery } from './reviews.js';

/** Which diff a note is on: the Session diff against its base, or uncommitted work. */
export const NOTE_SCOPES = ['branch', 'working', 'staged'] as const;

const Note = z.strictObject({
  id: z.string().min(1),
  path: z.string().min(1),
  /** First and last 1-based line on the diff's new side; both 0 for a note on the whole file. */
  line: z.number().int().min(0),
  end: z.number().int().min(0),
  scope: z.enum(NOTE_SCOPES),
  text: z.string().min(1),
  /** The lines as they read when the note was written; empty for a file note. */
  quoted: z.string(),
  /** The Git blob of the file the note was written on. */
  blob: z.string().min(1),
  at: z.string(),
  sentAt: z.string().optional(),
  /** The session it was sent to: its own, or another (mesa review notes send --to). */
  sentTo: z.string().optional(),
});
export type ReviewNote = z.infer<typeof Note>;
/** A note as it reads now: at the lines its quote is on, and `stale` when that quote is gone. */
export type ListedNote = ReviewNote & { stale: boolean };

/**
 * What a notes send did: the session it sent to (`to`), the notes it sent, the stale ones it left,
 * and its delivery, if any; a send to a new session has none, as its goal carries them.
 */
export type NotesSent = {
  to: string;
  sent: string[];
  stale: string[];
  delivery?: ReviewDelivery;
  /** What a send to a new session could not do cleanly; a delivery keeps its own. */
  warning?: string;
};

// Pushes to the paired phone (#1016): a session's question, permission or finished notice, sealed
// so the broker sends it without reading it (ADR-0014's 2026-11-11 amendment).

export type PushOutcome = {
  status: 'off' | 'none' | 'unpaired' | 'at-desk' | 'pushed' | 'failed';
  pushed: string[];
  /** Notices whose push failed: still in the Inbox, never tried again. */
  failed: { id: string; error: string }[];
};

import type { PlacementReply } from '../sessions/signals/placements.js';

/** What one placing call did with one session: its reply saved, or dropped as stale. */
export type Placed = { id: string; key: string } & (
  | { saved: PlacementReply }
  | { dropped: string }
);

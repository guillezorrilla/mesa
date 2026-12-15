export type LinearTeam = { id: string; key: string; name: string; color?: string };

/** A team's cycle: its name (Cycle 42 when it has none), and its first and last day. */
export type LinearCycle = { id: string; name: string; startsAt: string; endsAt: string };

/** A project a view can follow: its lead, and how far along it is, from 0 to 1. */
export type LinearProject = { id: string; name: string; lead?: string; progress: number };

/** A custom view of issues: whose it is (shared with the workspace, or the person's) and its team. */
export type LinearCustomView = { id: string; name: string; shared: boolean; team?: LinearTeam };

// First-run discovery's bulk (CONTEXT.md, First-run discovery): project folders registered, and
// the native conversations discovery places in each adopted as resumable sessions.

/** One session adopted from a native conversation. */
export type DiscoveredAdoption = {
  id: string;
  agentSessionId: string;
  agent: 'claude' | 'codex';
  name?: string;
  /**
   * The registered project its cwd is in, when not the folder's (a linked worktree registered as
   * its own project): it is adopted there, as `mesa adopt` would place it.
   */
  project?: string;
};
export type DiscoveryAdoption = {
  /** The project's name. */
  project: string;
  /** Whether this run registered it. */
  registered: boolean;
  /** Past conversations, recorded only. */
  adopted: DiscoveredAdoption[];
  /** Running sessions, reopened in Mesa windows (`live`). */
  reopened: DiscoveredAdoption[];
  failed: { agentSessionId: string; reason: string }[];
  /** The adoption warning, when a running session was reopened. */
  warning?: string;
};

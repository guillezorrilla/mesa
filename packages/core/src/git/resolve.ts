import type { AgentHandoff } from './agent-handoff.js';

/** A conflict hand-off: the session it went to, and the file holding every hunk. */
export type ConflictHandoff = AgentHandoff & { conflictsFile: string };

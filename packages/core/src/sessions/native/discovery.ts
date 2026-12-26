import type { ProjectCandidate } from '../../projects/discover.js';
import type { UNSUPPORTED_HISTORY } from './history.js';

// What runs and ran on this machine outside Mesa, machine-wide: the project folders native
// conversations ran in, the running sessions no profile holds, and the recent conversations.
// Read only: nothing is recorded (CONTEXT.md, Adopted session).

/** A folder native conversations ran in, as a project candidate. */
export type NativeProject = ProjectCandidate & {
  registered: boolean;
  conversations: number;
  live: number;
};
export type NativeLive = {
  agent: 'claude' | 'codex';
  id: string;
  cwd: string;
  /** Its project folder (projectFolder), none when it has none. */
  project: string | null;
  name?: string;
  /** Its first prompt, on one line (native-prompt.ts): what shows when it has no name. */
  prompt?: string;
  /** When its transcript or rollout was last written. */
  updatedAt?: string;
  status?: string;
};
export type NativeConversation = {
  agent: 'claude' | 'codex';
  id: string;
  cwd: string;
  project: string | null;
  updatedAt: string;
  name?: string;
};
export type NativeDiscovery = {
  since: string;
  days: number;
  projects: NativeProject[];
  live: NativeLive[];
  conversations: NativeConversation[];
  total: number;
  /** Of `total`, those in no project folder: all of them, not only the ones listed. */
  unplaced: number;
  truncated: boolean;
  unsupported: typeof UNSUPPORTED_HISTORY;
};

import type { Config } from '../profile/config.js';
import type { Project } from './project-file.js';
import type { PendingScripts } from './trust.js';

export type ProjectRow = {
  name: string;
  label: string;
  path: string;
  /** The project's preferred agent, else the profile's default. */
  agent: string | null;
  priority: number | null;
  skills: string[];
  /** The settings its mesa.yaml overrides, as written there. */
  overrides: ProjectOverrides;
  /** Its session terminals' theme: the project's override, else the profile's. */
  terminalTheme: Config['terminal']['theme'] | null;
  /** Whether its sessions show the Logs button: the project's override, else the profile's. */
  logsPanel: boolean;
  /** Its mesa.yaml's setup, teardown and check this profile has not approved, which will not run. */
  unapproved: PendingScripts;
  /** False when the directory or its mesa.yaml is gone; the other fields are then unknown. */
  exists: boolean;
  pinned: boolean;
  hidden: boolean;
  /** Its session cards' order in the Sessions tab (orderSessions); empty keeps oldest first. */
  sessionOrder: string[];
};

/** The profile settings a project's mesa.yaml overrides, as written there. */
export type ProjectOverrides = Pick<
  Project,
  'worktrees' | 'git' | 'terminal' | 'logs' | 'advisor' | 'check' | 'sharing'
>;

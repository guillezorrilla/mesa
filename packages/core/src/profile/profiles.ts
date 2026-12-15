/** One profile as `mesa profile list` shows it. */
export type ProfileRow = {
  name: string;
  dir: string;
  /** Its vault; null when its config does not read. */
  vault: string | null;
  projects: number;
  /** Windows still running on its tmux server. */
  liveSessions: number;
  /** When a session record or its config last changed, ISO. */
  lastUsed: string;
  /** The profile this command runs under. */
  current: boolean;
  /** The profile the app opens when no MESA_PROFILE is set (`mesa profile use`). */
  app: boolean;
};

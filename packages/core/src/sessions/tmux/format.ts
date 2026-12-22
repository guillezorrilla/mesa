// How Mesa names and reads tmux windows: targets, the list format, and what a pane runs.

/** One window on Mesa's server: the project names the tmux session, the window one agent session. */
export type WindowTarget = { project: string; window: string };

export type TmuxWindow = WindowTarget & {
  index: number;
  /** Null once the process exited, from tmux 3.8 on. */
  panePid: number | null;
  /** What the pane runs now: claude shows as its version string (`2.1.282`), a shell as `zsh`. */
  command: string;
  path: string;
  /** Last activity in the window, ISO. */
  activity: string;
  /** The process exited; `remain-on-exit` keeps the pane and its output. */
  dead: boolean;
  /** How it exited, once dead: its exit status, or the signal that killed it (`kill`). */
  deadStatus?: number;
  deadSignal?: string;
  /** Held at a phone's size (holdWindow), its `window-size` manual, until the Mac takes it back. */
  held: boolean;
};

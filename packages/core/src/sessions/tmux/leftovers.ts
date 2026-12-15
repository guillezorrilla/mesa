/**
 * A tmux server named for a Mesa profile (`mesa-<profile>`) whose profile folder is gone: its
 * socket, its live windows, and `inUse` when one of them was active within the hour, or tmux did
 * not say what it holds.
 */
export type LeftoverServer = { profile: string; socket: string; windows: number; inUse: boolean };

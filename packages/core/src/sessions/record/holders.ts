/** A worktree of a session's that a newer session took over, which is `holder`'s now, branch and all. */
export type TakenOver = { project: string; worktree: string; holder: string };

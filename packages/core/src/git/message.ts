// Git text (CONTEXT.md, Skill run): a commit message, or a pull request's title and body, written
// by a `git-text` run from the project's recipe, filled with the checkout's change; nothing is
// committed or opened here.

/** What a git text run reports: the run that wrote it, how long it took, and its cost. */
export type GitTextRunInfo = { session: string; durationMs: number; costUsd?: number };
export type GitMessage = { message: string; run: GitTextRunInfo };
export type GitPullRequestText = { title: string; body: string; run: GitTextRunInfo };

/** The worktree commands a project's mesa.yaml may name, which run on this machine. */
export const WORKTREE_SCRIPTS = ['setup', 'teardown'] as const;
/** Every command a project's mesa.yaml names that runs here: its worktree scripts and its check. */
export const TRUSTED_SCRIPTS = [...WORKTREE_SCRIPTS, 'check'] as const;
export type TrustedScript = (typeof TRUSTED_SCRIPTS)[number];
/** A script waiting for approval: its exact argv and the fingerprint that approves it. */
export type PendingScripts = Partial<
  Record<TrustedScript, { argv: string[]; fingerprint: string }>
>;

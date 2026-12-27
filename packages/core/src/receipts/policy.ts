/** Kept entries, including explicit refresh audits. Historical receipts may have no kind. */
export const RECORD_KINDS = [
  'decision',
  'guardrail',
  'vault-change',
  'connection',
  'refresh',
  'automation',
  // A Vault capture: the notes one session's capture saved, or why it saved none.
  'capture',
  // A worker's branch merged into its parent's checkout (`mesa merge`), or stopped on conflicts;
  // or a pull request merged on GitHub or Bitbucket (`mesa prs merge`).
  'merge',
  // A phone paired with the profile or unpaired from it (`mesa phone pair|unpair`, CONTEXT.md, Pairing),
  // or a text file of a session's checkout edited on it.
  'phone',
  // A person's answer to a session's permission or question prompt (`mesa answer`, CONTEXT.md, Pending prompt).
  'answer',
  // The finished worktrees `mesa worktrees sweep` removed from one project.
  'worktree-cleanup',
  // One look at recent sessions for bots to suggest (`mesa bots suggest`, CONTEXT.md, Bot).
  'bot-suggestions',
  // A session's share sealed, sent, updated or removed (`mesa share`, CONTEXT.md, Share).
  'share',
] as const;
export type RecordKind = (typeof RECORD_KINDS)[number];

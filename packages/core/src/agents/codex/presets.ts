// Codex's approval presets (#1222): an approval policy and a sandbox under one name, as Codex's
// /approvals offers them. Mesa sets one from its next turn (appserver/runner.ts) and its picker
// names them (sessions/host/control-choices.ts).

/** Codex's approval presets, as its /approvals names them: an approval policy and a sandbox. */
export const CODEX_PRESETS = [
  {
    id: 'read-only',
    label: 'Read only',
    description: 'Reads files and answers; asks before editing, running commands or going online',
    approvalPolicy: 'on-request',
    sandbox: 'readOnly',
  },
  {
    id: 'auto',
    label: 'Auto',
    description: 'Edits and runs commands in the workspace; asks before leaving it or going online',
    approvalPolicy: 'on-request',
    sandbox: 'workspaceWrite',
  },
  {
    id: 'full-access',
    label: 'Full access',
    description: 'Edits, runs commands and goes online without asking',
    approvalPolicy: 'never',
    sandbox: 'dangerFullAccess',
  },
] as const;

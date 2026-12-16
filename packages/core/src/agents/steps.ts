// What an agent did between its messages, read from its transcript beside them (#1143): its tool
// calls, its file edits and its reasoning, as orca's chat shows them. Each agent's own lines are
// read under agents/<agent>/steps.ts; this file holds the shapes and the pass they share.

/** What a tool call did, by the kind of work, as orca's chat words and draws it. */
export type ToolKind =
  | 'read'
  | 'search'
  | 'list'
  | 'command'
  | 'web'
  | 'agent'
  | 'plan'
  | 'script'
  | 'other';

/** Where a tool call or an edit is: still running, done, or failed. */
export type StepStatus = 'running' | 'done' | 'failed';

/**
 * One step: a tool call (its kind, its tool's name, a one-line target such as a path or a
 * command, whether it failed, and what it printed), an edit of one file (its path, lines added
 * and removed, and the hunk as `+`/`-`/` ` lines), or a passage of reasoning. `id` is stable
 * across reads of the same transcript.
 */
export type TranscriptStep =
  | {
      type: 'tool';
      id: string;
      kind: ToolKind;
      name: string;
      target: string;
      status: StepStatus;
      output: string;
    }
  | {
      type: 'edit';
      id: string;
      path: string;
      added: number;
      removed: number;
      hunk: string[];
      status: StepStatus;
    }
  | { type: 'thought'; id: string; text: string };

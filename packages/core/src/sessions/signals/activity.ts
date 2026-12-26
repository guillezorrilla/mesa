// What a working session is doing, read from the hook log it already keeps (ADR-0003): no new
// hook. The Office draws it (CONTEXT.md, Office).

export type ActivityKind =
  | 'writing'
  | 'reading'
  | 'running'
  | 'searching'
  | 'delegating'
  | 'thinking';

/** What its main agent last did this turn: the kind of work, and the tool when there was one. */
export type Activity = { kind: ActivityKind; tool?: string; at: string };

/** A subagent its main agent started that has not stopped. */
export type Subagent = { id: string; type?: string; since: string };

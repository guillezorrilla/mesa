import type { Override } from '../../decisions/guardrail.js';

export type Sent = {
  sent: true;
  session: string;
  project: string;
  /** The session that sent it, or null. */
  from: string | null;
  chars: number;
  /** What let it past the guardrail: --yes or a person's yes on an ask, --force. */
  override?: Override;
  /** Sent, but an event could not be written. */
  warning?: string;
  /** It slept, and the send woke it first (CONTEXT.md, Sleeping session). */
  woke?: true;
  /** Sent to a Structured session mid-turn: its agent takes it when the turn ends (ADR-0029). */
  queued?: true;
};

import type { Override } from '../../decisions/guardrail.js';

export type Sent = {
  sent: boolean;
  /** Accepted for a future agent hook, or held by a paused bot. */
  waiting?: 'hook' | 'paused' | 'uncertain';
  via?: 'codex-queue';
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
  /** Waiting for a Terminal hook, a bot resume or the next Chat turn. */
  queued?: true;
};

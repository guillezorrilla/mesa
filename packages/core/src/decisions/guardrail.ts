import type { Decision } from './types.js';

export type Verdict = 'allow' | 'ask' | 'block';

/** What the guardrail answers: its verdict, why in words, and the Decision behind it. */
export type GuardrailCheck = { verdict: Verdict; reason: string; decision: Decision };

/** How an action got past an ask (`--yes`, or a person's yes) or a block (`--force`). */
export type Override = 'yes' | 'confirmed' | 'force';

import type { SendResult } from '@mesa/core/phone';

/** What the composer says after a send: why the guardrail stopped it, or that it is unsure; none once sent or queued, which the chat shows. */
export function sendNoteText({ status, reason }: SendResult): string | undefined {
  const why = reason ?? 'no reason given';
  if (status === 'ask') return `The guardrail asks first: ${why}.`;
  if (status === 'blocked') return `The guardrail blocked it: ${why}. Nothing was sent.`;
  if (status === 'uncertain') return reason ?? 'Check the conversation before resending.';
  return undefined;
}

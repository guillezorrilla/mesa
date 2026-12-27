import type { SendResult } from '@mesa/core/phone';

/** What the composer says after a send: why the guardrail stopped it, or that it waits; none once sent. */
export function sendNoteText({ status, reason }: SendResult): string | undefined {
  const why = reason ?? 'no reason given';
  if (status === 'ask') return `The guardrail asks first: ${why}.`;
  if (status === 'blocked') return `The guardrail blocked it: ${why}. Nothing was sent.`;
  if (status === 'uncertain') return reason ?? 'Check the conversation before resending.';
  if (status === 'queued') return reason ?? 'Queued for the next delivery opportunity.';
  return undefined;
}

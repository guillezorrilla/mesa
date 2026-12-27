import type { SessionChat } from '@mesa/core';
import type { ChatSubmission } from '../../selected/prompt/useSessionPrompt';

/** Both the composer and queued messages offer the delivery the host supports. */
export const midTurn = {
  steer: { action: 'steer', label: 'Steer', hint: 'Steer Codex now or queue for the next turn.' },
  midTurn: {
    action: 'send',
    label: 'Send mid-turn',
    hint: 'Claude accepts mid-turn input. Queue waits for the next turn.',
  },
  next: { action: 'queue', label: 'Queue', hint: undefined },
} as const satisfies Record<
  NonNullable<SessionChat['delivery']>,
  { action: ChatSubmission['action']; label: string; hint?: string }
>;

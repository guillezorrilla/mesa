import { agentLabel } from '@mesa/core/browser';

/** The project's agent as the review calls it: Claude, not its program's name. */
export const agentWord = (agent: string | null | undefined) =>
  agent === 'claude' ? 'Claude' : agent ? agentLabel(agent) : 'the agent';

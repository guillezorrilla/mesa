import { agentLabel } from '@mesa/core/browser';

/** An agent as a person is told who answers: Claude, not its program's name. */
export const agentWord = (agent: string | null | undefined) =>
  agent === 'claude' ? 'Claude' : agent ? agentLabel(agent) : 'the agent';

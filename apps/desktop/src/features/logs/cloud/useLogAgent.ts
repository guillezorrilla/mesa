import { AGENT_LABELS, AGENT_NAMES, type Agent, DEFAULT_AGENT } from '@mesa/core/browser';
import { useAgentOf } from '@/features/models/useDefaultAgent';
import { useProfileKeptLive } from '@/lib/profileKept';

/** One choice for both views. Clearing the override follows later changes to Mesa's default. */
export function useLogAgent() {
  const preferred = useAgentOf(undefined) ?? DEFAULT_AGENT;
  const [kept, change] = useProfileKeptLive<Agent | undefined>('logs', 'agent', undefined);
  const choose = (next: Agent | undefined) => change(() => next);
  const picked = AGENT_NAMES.find((agent) => agent === kept);
  const agent = picked ?? preferred;
  return { preferred, picked, agent, name: logAgentName(agent), choose };
}

export const logAgentName = (agent: Agent) => (agent === 'claude' ? 'Claude' : AGENT_LABELS[agent]);

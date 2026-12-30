import { AGENT_NAMES, type Agent } from '@mesa/core/browser';
import { useProfileKeptLive } from '@/lib/profileKept';
import { agentWord } from './agentWord';

/**
 * Who `area`'s questions go to, one choice kept on this Mac. Clearing it (`choose(undefined)`)
 * follows later changes of `preferred`, the agent used with none chosen.
 */
export function useAskAgent<Preferred extends Agent | undefined>(
  area: 'logs' | 'reviews',
  preferred: Preferred,
) {
  const [kept, change] = useProfileKeptLive<Agent | undefined>(area, 'agent', undefined);
  const picked = AGENT_NAMES.find((agent) => agent === kept);
  const agent = (picked ?? preferred) as Agent | Preferred;
  const choose = (next: Agent | undefined) => change(() => next);
  return { preferred, picked, agent, name: agentWord(agent), choose };
}

export type AskAgent = ReturnType<typeof useAskAgent>;

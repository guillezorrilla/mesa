import { useOnFocus } from '@/lib/useOnFocus';
import { useAgentsContext } from './agentsContext';

/** The Agents tab's data (AgentsProvider), its bots and open gates asked again on focus (back from one resolved). */
export function useAgents() {
  const agents = useAgentsContext();
  useOnFocus(() => {
    agents.refreshGates();
    agents.bots.refresh();
  });
  return agents;
}

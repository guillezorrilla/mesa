import type { Agent } from '@mesa/core';
import { useOptional } from '@/lib/calls/useCommand';

/** What a bot can have on `agent`, as Mesa says it; none until that is read. */
export const useAgentBots = (agent: Agent | undefined) => {
  const agents = useOptional('agents.list').data;
  return agent && agents?.[agent]?.bots;
};

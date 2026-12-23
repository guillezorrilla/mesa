import { AGENT_NAMES, type Agent, DEFAULT_AGENT } from '@mesa/core/browser';
import { useOptional } from '@/lib/calls/useCommand';

/** The agent `project` starts sessions and bots on with none given: its own, else the profile's. */
export function useDefaultAgent(project: string): Agent | undefined {
  const { data: config } = useOptional('config.get');
  const { data: projects } = useOptional('projects.list');
  if (!config || !projects) return undefined;
  const agent = projects.find(({ name }) => name === project)?.agent ?? config.defaultAgent;
  return AGENT_NAMES.find((name) => name === agent) ?? DEFAULT_AGENT;
}

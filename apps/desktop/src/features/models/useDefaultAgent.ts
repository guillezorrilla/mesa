import type { ProjectRow } from '@mesa/core';
import { AGENT_NAMES, type Agent, DEFAULT_AGENT } from '@mesa/core/browser';
import { useOptional } from '@/lib/calls/useCommand';

/** The agent `project` starts sessions and bots on with none given: its own, else the profile's. */
export function useDefaultAgent(project: string): Agent | undefined {
  const { data: projects } = useOptional('projects.list');
  const agent = useAgentOf(projects?.find(({ name }) => name === project));
  return projects && agent;
}

/** useDefaultAgent for a project already read; none is General. */
export function useAgentOf(project: ProjectRow | undefined): Agent | undefined {
  const { data: config } = useOptional('config.get');
  if (!config) return undefined;
  const agent = project?.agent ?? config.defaultAgent;
  return AGENT_NAMES.find((name) => name === agent) ?? DEFAULT_AGENT;
}

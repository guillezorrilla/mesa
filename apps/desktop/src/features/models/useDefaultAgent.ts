import { useOptional } from '@/lib/useCommand';

/** The agent `project` starts sessions and bots on with none given: its own, else the profile's. */
export function useDefaultAgent(project: string): 'claude' | 'codex' | undefined {
  const { data: config } = useOptional('config.get');
  const { data: projects } = useOptional('projects.list');
  if (!config || !projects) return undefined;
  const agent = projects.find(({ name }) => name === project)?.agent ?? config.defaultAgent;
  return agent === 'codex' ? 'codex' : 'claude';
}

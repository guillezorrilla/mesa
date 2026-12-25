import { useCommand } from '@/lib/calls/useCommand';

/** How `project` is reviewed: its defaults, with the score a finding needs, and my voice. */
export function useReviewRules(project: string) {
  const defaults = useCommand('prs.defaults', { project });
  const voice = useCommand('prs.voice');
  return { defaults: defaults.data, voice: voice.data };
}

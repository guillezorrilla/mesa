import type { ReviewMode } from '@mesa/core';
import { useCommand, useRun } from '@/lib/calls/useCommand';

/**
 * What `project`'s reviews usually do with their comments, and `save` to change it. Undefined until
 * read; drafts when it cannot be, as only a choice the person made posts.
 */
export function useUsualReview(project: string) {
  const read = useCommand('prs.defaults', { project });
  const run = useRun();
  const save = async (review: ReviewMode) => {
    const saved = await run('prs.defaults', { project, review });
    if (!saved) return;
    read.mutate(() => saved);
    // The other rows of the Reviews list on this project too.
    void read.refreshEverywhere();
  };
  const usual = read.data?.review ?? (read.error ? 'drafts' : undefined);
  return { usual, save };
}

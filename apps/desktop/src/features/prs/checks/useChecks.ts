import { useOptional } from '@/lib/calls/useCommand';
import type { WhichPr } from '@/lib/client/projects/prs';
import { useEvery } from '@/lib/time/useEvery';

const EVERY_MS = 30_000;
/** While a check runs, so its end shows soon. */
const RUNNING_MS = 10_000;

/** A pull request with its checks and comments, read again while it shows. */
export function useChecks(project: string, which: WhichPr) {
  const read = useOptional('prs.checks', { project, ...which });
  useEvery(read.refresh, read.data?.state === 'pending' ? RUNNING_MS : EVERY_MS);
  return read;
}

import { useCommand } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';

/** How often a running import's progress is read again. */
const POLL_MS = 1_000;

/**
 * `project`'s running import (`mesa import status`), read again every second while one runs or
 * `starting` says one is about to: it may have been started here, in another window, or by the CLI.
 */
export function useImportProgress(project: string, starting: boolean) {
  const status = useCommand('imports.status', { project });
  const progress = status.data?.progress ?? null;
  const live = starting || Boolean(progress);
  useEvery(status.refresh, live ? POLL_MS : undefined);
  return progress;
}

import type { StaleRemoved, WorktreeProgress } from '@mesa/core';
import type { useCall } from '@/lib/useCommand';
import { watchProgress } from './watchProgress';

type Call = ReturnType<typeof useCall>;

/** What a batch removed, why each one that stopped it stays, by path, or why it did not start. */
export type Removal = { removed?: StaleRemoved; failed: Record<string, string>; error?: string };

/** Forgets the project's registrations whose folder is gone; why not, when it is refused. */
export async function forgetLost(call: Call, project: string) {
  const preview = await call('worktrees.preview', { project, action: 'cleanup' });
  if (!preview.ok) return preview.error.message;
  if (!preview.data.allowed) return preview.data.reasons.join('; ');
  const { token } = preview.data;
  const done = await call('worktrees.apply', { project, action: 'cleanup', token });
  return done.ok ? done.data.warning : done.error.message;
}

/** Removes the finished worktrees at `paths` under one token; `onStep` hears how far it is. */
export async function removeFinished(
  call: Call,
  project: string,
  paths: string[],
  onStep: (at: NonNullable<WorktreeProgress['remove']>) => void,
): Promise<Removal> {
  if (paths.length === 0) return { failed: {} };
  const preview = await call('worktrees.previewStale', { project, paths });
  if (!preview.ok) return { failed: {}, error: preview.error.message };
  // One that is no longer finished stops it here, before anything is removed.
  const failed = Object.fromEntries(preview.data.leftOut.map(({ path, reason }) => [path, reason]));
  for (const path of paths) {
    if (!failed[path] && !preview.data.rows.some((row) => row.path === path)) {
      failed[path] = 'it is no longer a worktree of this project';
    }
  }
  if (Object.keys(failed).length > 0) return { failed };
  const { token } = preview.data;
  const applied = await watchProgress(
    call,
    project,
    call('worktrees.applyStale', { project, token }),
    (at) => at.remove && onStep(at.remove),
  );
  if (!applied.ok) return { failed: {}, error: applied.error.message };
  const stop = applied.data.failed;
  return { removed: applied.data, failed: stop ? { [stop.path]: stop.message } : {} };
}

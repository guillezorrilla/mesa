import type { WorktreeProgress } from '@mesa/core';
import type { Call } from '@/lib/calls/useCommand';

/** How often a running scan's or removal's progress is read. */
const LOOK_MS = 1_000;

/** `work`, with `look` hearing the project's progress (mesa worktrees progress) while it runs. */
export async function watchProgress<T>(
  call: Call,
  project: string,
  work: Promise<T>,
  look: (at: WorktreeProgress) => void,
) {
  let running = true;
  const timer = window.setInterval(async () => {
    const at = await call('worktrees.progress', { project });
    if (running && at.ok) look(at.data);
  }, LOOK_MS);
  try {
    return await work;
  } finally {
    running = false;
    window.clearInterval(timer);
  }
}

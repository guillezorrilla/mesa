import type { Call } from '@/lib/calls/useCommand';

/** Forgets the project's registrations whose folder is gone; why not, when it is refused. */
export async function forgetLost(call: Call, project: string) {
  const preview = await call('worktrees.preview', { project, action: 'cleanup' });
  if (!preview.ok) return preview.error.message;
  if (!preview.data.allowed) return preview.data.reasons.join('; ');
  const { token } = preview.data;
  const done = await call('worktrees.apply', { project, action: 'cleanup', token });
  return done.ok ? done.data.warning : done.error.message;
}

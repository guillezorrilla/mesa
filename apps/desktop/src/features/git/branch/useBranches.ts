import { warningOf } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { type useCommand, useRun } from '@/lib/calls/useCommand';

/**
 * Creates, checks out and deletes a checkout's local branches, and reads `branches` again after.
 * `onDone` runs once Git has done it, before that read.
 */
export function useBranches(
  target: { project: string; checkout?: string },
  branches: ReturnType<typeof useCommand<'git.branches'>>,
  onChanged: () => void,
) {
  const run = useRun();
  const { acting, act } = useAct();
  const changed = async () => {
    await branches.refresh();
    onChanged();
  };
  const create = (name: string, base: string, onDone: () => void) =>
    act(async () => {
      const result = await run('git.branchCreate', { ...target, name, base: base || undefined });
      if (!result) return undefined;
      onDone();
      await changed();
      return warningOf(result);
    });
  const change = (action: 'checkout' | 'delete', name: string, onDone?: () => void) =>
    act(async () => {
      const result = await run(action === 'checkout' ? 'git.branchCheckout' : 'git.branchDelete', {
        ...target,
        name,
      });
      if (!result) return undefined;
      onDone?.();
      await changed();
      return warningOf(result);
    });
  /** Makes `branch` from where the checkout is, and moves it there. */
  const start = (branch: string) =>
    act(async () => {
      const made = await run('git.branchCreate', { ...target, name: branch });
      const moved = made && (await run('git.branchCheckout', { ...target, name: branch }));
      // Refused, as while a session works there: no branch is left behind.
      if (made && !moved) await run('git.branchDelete', { ...target, name: branch });
      await changed();
      return warningOf(moved || undefined);
    });
  return { acting, create, start, change };
}

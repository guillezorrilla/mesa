import { useState } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';

/** A checkout's local branches: the new one being named, and creating, checking out and deleting. */
export function useBranches(target: { project: string; checkout?: string }, onChanged: () => void) {
  const [name, setName] = useState('');
  const [base, setBase] = useState('');
  const [deleteName, setDeleteName] = useState<string>();
  const branches = useCommand('git.branches', target);
  const run = useRun();
  const { acting, act } = useAct();
  const changed = async () => {
    await branches.refresh();
    onChanged();
  };
  const create = () =>
    act(async () => {
      const result = await run('git.branchCreate', {
        ...target,
        name,
        base: base || undefined,
      });
      if (!result) return undefined;
      setName('');
      setBase('');
      await changed();
      return warningOf(result);
    });
  const change = (action: 'checkout' | 'delete', branch: string) =>
    act(async () => {
      const input = { ...target, name: branch };
      const result =
        action === 'checkout'
          ? await run('git.branchCheckout', input)
          : await run('git.branchDelete', input);
      if (!result) return undefined;
      setDeleteName(undefined);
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
  return {
    branches,
    name,
    setName,
    base,
    setBase,
    /** The branch whose delete asks to be confirmed. */
    deleteName,
    setDeleteName,
    acting,
    create,
    start,
    change,
  };
}

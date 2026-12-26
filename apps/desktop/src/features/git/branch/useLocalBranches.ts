import { useState } from 'react';
import { useCommand } from '@/lib/calls/useCommand';
import { useBranches } from './useBranches';

/** A checkout's local branches, the new one being named, and the one whose delete asks to be confirmed. */
export function useLocalBranches(
  target: { project: string; checkout?: string },
  onChanged: () => void,
) {
  const [name, setName] = useState('');
  const [base, setBase] = useState('');
  const [deleteName, setDeleteName] = useState<string>();
  const branches = useCommand('git.branches', target);
  const { acting, create, change } = useBranches(target, branches, onChanged);
  const stopDelete = () => setDeleteName(undefined);
  return {
    branches,
    name,
    setName,
    base,
    setBase,
    deleteName,
    setDeleteName,
    stopDelete,
    acting,
    create: () =>
      create(name, base, () => {
        setName('');
        setBase('');
      }),
    change: (action: 'checkout' | 'delete', branch: string) => change(action, branch, stopDelete),
  };
}

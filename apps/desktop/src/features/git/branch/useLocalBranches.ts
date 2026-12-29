import { useState } from 'react';
import type { GitColumnState } from '../column/useGitColumn';

/** A checkout's local branches, the new one being named, and the one whose delete asks to be confirmed. */
export function useLocalBranches(branch: GitColumnState['branch']) {
  const [name, setName] = useState('');
  const [base, setBase] = useState('');
  const [deleteName, setDeleteName] = useState<string>();
  const { branches, acting, create, change } = branch;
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

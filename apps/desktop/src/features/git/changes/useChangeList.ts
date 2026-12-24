import { useState } from 'react';
import { useListMode } from '../diff/fileList/useListMode';
import { useDiffLook } from '../diff/look/useDiffLook';
import { gitSections } from './gitChanges';
import { listOrder } from './listOrder';
import type { useGitChanges } from './useGitChanges';
import { useGitWork } from './useGitWork';
import { workFiles } from './workFiles';

/** A checkout's uncommitted changes as a list shows them: filtered, as a tree or flat, with their patches. */
export function useChangeList(
  target: { project: string; checkout?: string },
  git: ReturnType<typeof useGitChanges>,
) {
  const { look, change: changeLook } = useDiffLook();
  const work = useGitWork(target, git, look);
  const [filter, setFilter] = useState('');
  const [tree, toggleTree] = useListMode();
  const changes = git.status.data?.changes ?? [];
  const sections = gitSections(changes, filter);
  // The list and the diff show the files in one order, which is the list's.
  const files = workFiles(listOrder(sections, tree), work.patches ?? { staged: [], unstaged: [] });
  return { look, changeLook, work, filter, setFilter, tree, toggleTree, changes, sections, files };
}

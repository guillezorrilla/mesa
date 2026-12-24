import { useState } from 'react';
import { useEvery } from '@/lib/time/useEvery';
import { useBranches } from '../branch/useBranches';
import { gitSections } from '../changes/gitChanges';
import { listOrder } from '../changes/listOrder';
import { useGitChanges } from '../changes/useGitChanges';
import { useGitWork } from '../changes/useGitWork';
import { workFiles } from '../changes/workFiles';
import type { DiffFile } from '../diff/diffFiles';
import { useListMode } from '../diff/fileList/useListMode';
import { useDiffLook } from '../diff/look/useDiffLook';

/** The agent writes meanwhile, so what shows is read again. */
const EVERY_MS = 10_000;

/** A checkout's branch and uncommitted changes as the Git column lists them, with what acts on them. */
export function useGitColumn(target: { project: string; checkout?: string }) {
  const [filter, setFilter] = useState('');
  const { look } = useDiffLook();
  const branch = useBranches(target, () => void git.changed());
  const listed = branch.branches;
  const git = useGitChanges(target, () => void listed.refresh());
  const work = useGitWork(target, git, look);
  const [tree, toggleTree] = useListMode();
  useEvery(git.changed, EVERY_MS);
  const status = git.status.data;
  const changes = status?.changes ?? [];
  const sections = gitSections(changes, filter);
  const files: DiffFile[] = workFiles(
    listOrder(sections, tree),
    work.patches ?? { staged: [], unstaged: [] },
  );
  const name = status?.branch ?? undefined;
  const base = listed.data?.default?.replace(/^origin\//, '');
  const current = listed.data?.branches.find((each) => each.current);
  return {
    git,
    changes,
    staged: gitSections(changes, '').find(({ title }) => title === 'Staged')?.entries ?? [],
    unstaged: gitSections(changes, '').find(({ title }) => title === 'Changes')?.entries ?? [],
    sections,
    files,
    filter,
    setFilter,
    tree,
    toggleTree,
    branch: {
      ...branch,
      name,
      /** What it goes into; none without a default branch. */
      base,
      /** The ref its commits are counted from. */
      baseRef: listed.data?.default ?? undefined,
      ahead: listed.data?.ahead ?? 0,
      /** It is on origin under its own name, so a push needs no other step. */
      published: Boolean(name) && current?.upstream === `origin/${name}`,
    },
  };
}

export type GitColumnState = ReturnType<typeof useGitColumn>;

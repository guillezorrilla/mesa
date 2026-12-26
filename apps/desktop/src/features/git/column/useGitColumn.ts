import { useCommand } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';
import { useBranches } from '../branch/useBranches';
import { gitSections } from '../changes/gitChanges';
import { useChangeList } from '../changes/useChangeList';
import { useGitChanges } from '../changes/useGitChanges';

/** The agent writes meanwhile, so what shows is read again. */
const EVERY_MS = 10_000;

/** A checkout's branch and uncommitted changes as the Git column lists them, with what acts on them. */
export function useGitColumn(target: { project: string; checkout?: string }) {
  const listed = useCommand('git.branches', target);
  const git = useGitChanges(target, () => void listed.refresh());
  const branch = useBranches(target, listed, () => void git.changed());
  const list = useChangeList(target, git);
  useEvery(git.changed, EVERY_MS);
  const status = git.status.data;
  const all = gitSections(list.changes, '');
  const name = status?.branch ?? undefined;
  const base = listed.data?.default?.replace(/^origin\//, '');
  const current = listed.data?.branches.find((each) => each.current);
  return {
    git,
    ...list,
    staged: all.find(({ title }) => title === 'Staged')?.entries ?? [],
    unstaged: all.find(({ title }) => title === 'Changes')?.entries ?? [],
    branch: {
      ...branch,
      branches: listed,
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

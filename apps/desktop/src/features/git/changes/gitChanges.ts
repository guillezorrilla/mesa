import type { GitChange } from '@mesa/core';

/** A path's name among a diff that has both what is staged and what is not. */
export const keyOf = (path: string, staged: boolean) => `${staged ? 'staged' : 'changes'}:${path}`;

/** A change as one list shows it: staged rows read the index column, the others the work tree. */
export type GitEntry = {
  /** Names it in the diff: a path can be listed twice, once staged and once not. */
  key: string;
  path: string;
  change: GitChange;
  staged: boolean;
  code: string;
};
export type GitSection = {
  title: 'Staged' | 'Changes';
  entries: GitEntry[];
  action: 'stage' | 'unstage';
};

/** The non-empty Staged and Changes sections of the changes whose path holds `filter`. */
export function gitSections(changes: readonly GitChange[], filter: string): GitSection[] {
  const wanted = changes.filter((change) =>
    change.path.toLowerCase().includes(filter.trim().toLowerCase()),
  );
  return [
    {
      title: 'Staged' as const,
      action: 'unstage' as const,
      entries: wanted
        // A conflicted file is not staged yet, whatever its index letter: it lists under Changes.
        .filter((change) => !change.conflicted && change.index !== ' ' && change.index !== '?')
        .map((change) => ({
          key: keyOf(change.path, true),
          path: change.path,
          change,
          staged: true,
          code: change.index,
        })),
    },
    {
      title: 'Changes' as const,
      action: 'stage' as const,
      entries: wanted
        .filter((change) => change.workingTree !== ' ')
        .map((change) => ({
          key: keyOf(change.path, false),
          path: change.path,
          change,
          staged: false,
          code: change.conflicted ? 'U' : change.workingTree,
        })),
    },
  ].filter((section) => section.entries.length);
}

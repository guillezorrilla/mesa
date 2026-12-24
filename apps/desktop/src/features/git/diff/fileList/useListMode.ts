import { useKept } from '@/lib/keptValue';

/** Whether lists of changed files show them in folders, one switch kept for every diff, and its toggle. */
export function useListMode() {
  const [kept, keep] = useKept('mesa.diff.files');
  const tree = kept !== 'list';
  // The tree is the default, so only the flat list is kept.
  return [tree, () => keep(tree ? 'list' : undefined)] as const;
}

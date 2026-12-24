import { useProfileKept } from '@/lib/profileKept';

/** Whether lists of changed files show them in folders, one switch kept for every diff, and its toggle. */
export function useListMode() {
  const [kept, keep] = useProfileKept<'list' | undefined>('diff', 'files', undefined);
  const tree = kept !== 'list';
  // The tree is the default, so only the flat list is kept.
  return [tree, () => keep(tree ? 'list' : undefined)] as const;
}

import { worktreeName } from '@mesa/core/browser';
import { useCommand } from '@/lib/calls/useCommand';
import { useKept } from '@/lib/keptValue';
import type { Checkout } from './CheckoutRow';

export const WORKTREE_SORTS = ['name', 'size', 'created'] as const;
export type WorktreeSort = (typeof WORKTREE_SORTS)[number];

const isSort = (value: string | undefined): value is WorktreeSort =>
  WORKTREE_SORTS.includes(value as WorktreeSort);

/**
 * How a project's Worktrees are ordered, Name by default, kept per profile across visits
 * and restarts.
 */
export function useWorktreeSort() {
  const profile = useCommand('profile.get').data?.profile;
  const [kept, keep] = useKept(profile && `mesa.worktrees.sort.${profile}`);
  const sort: WorktreeSort = isSort(kept) ? kept : 'name';
  const setSort = (next: WorktreeSort) => keep(next);
  return [sort, setSort] as const;
}

/**
 * The checkouts in `sort` order: by name, the main checkout first and then its worktrees' folders; by
 * size, largest first (one not measured last); or by when they were made, newest first (the main
 * checkout last).
 */
export function sortedCheckouts(checkouts: readonly Checkout[], sort: WorktreeSort): Checkout[] {
  const by: Record<WorktreeSort, (a: Checkout, b: Checkout) => number> = {
    name: (a, b) =>
      Number(b.main) - Number(a.main) || worktreeName(a).localeCompare(worktreeName(b)),
    size: (a, b) => (b.sizeBytes ?? -1) - (a.sizeBytes ?? -1),
    created: (a, b) => (b.createdAt ?? '').localeCompare(a.createdAt ?? ''),
  };
  return [...checkouts].sort(by[sort]);
}

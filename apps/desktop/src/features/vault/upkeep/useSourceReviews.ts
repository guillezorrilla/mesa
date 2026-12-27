import { useEffect } from 'react';
import { useCommandWhen } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';
import { useVaultRefresh } from '../useVaultLook';

/** Only reads local evidence. A completed import or a window returning to focus need not wait for the next look. */
export function useSourceReviews(project: string, revision: number, enabled = true) {
  const { data, busy, refresh } = useCommandWhen(enabled, 'vault.tidy', {
    project,
    reviewsOnly: true,
  });
  useVaultRefresh(revision, busy || !enabled, refresh);
  useEvery(refresh, enabled && !busy ? 60000 : undefined);
  useEffect(() => {
    if (!enabled) return;
    const read = () => void refresh();
    window.addEventListener('focus', read);
    return () => window.removeEventListener('focus', read);
  }, [enabled, refresh]);
  return { reviews: enabled ? (data?.reviews ?? []) : [], refresh };
}

import type { SourceReview, VaultTidy } from '@mesa/core';
import { useEffect, useState } from 'react';
import { useCommandWhen } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';
import { useVaultRefresh } from '../useVaultLook';

/** Only reads local evidence. A completed import or a window returning to focus need not wait for the next look. */
export function useSourceReviews(
  project: string,
  revision: number,
  enabled = true,
  manual?: VaultTidy,
) {
  const watching = enabled || !!manual?.reviews?.length;
  const { data, busy, refresh, mutate } = useCommandWhen(watching, 'vault.tidy', {
    project,
    reviewsOnly: true,
  });
  useVaultRefresh(revision, busy || !watching, refresh);
  useEvery(refresh, watching && !busy ? 60000 : undefined);
  useEffect(() => {
    if (!watching) return;
    const read = () => void refresh();
    window.addEventListener('focus', read);
    return () => window.removeEventListener('focus', read);
  }, [watching, refresh]);
  // An automatic check must not unmount a draft. Submission revalidates the preview in core.
  const [preview, setPreview] = useState<{ project: string; review: SourceReview }>();
  const pin = (review?: SourceReview) => setPreview(review && { project, review });
  const adopt = (list: VaultTidy) => {
    if (data) mutate(() => list);
  };
  const pending = (watching ? (data ?? manual) : undefined)?.reviews ?? [];
  const held = preview?.project === project ? preview.review : undefined;
  const reviews = held ? [held, ...pending.filter((r) => r.id !== held.id)] : pending;
  return { reviews, refresh, pin, adopt };
}

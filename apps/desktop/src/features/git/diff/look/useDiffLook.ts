import { useProfileKept } from '@/lib/profileKept';
import { DEFAULT_LOOK, type DiffLook } from './diffLook';

/** How diffs are drawn, kept for the profile, and what changes one part of it. */
export function useDiffLook() {
  const [kept, keep] = useProfileKept<Partial<DiffLook>>('diff', 'look', {});
  const look: DiffLook = { ...DEFAULT_LOOK, ...kept };
  return { look, change: (part: Partial<DiffLook>) => keep({ ...kept, ...part }) };
}

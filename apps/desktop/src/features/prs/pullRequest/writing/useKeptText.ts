import type { PrRef } from '@/lib/client/projects/prs';
import { useProfileKept } from '@/lib/profileKept';
import { prKey } from '../../prKey';

/**
 * Words being written on a pull request, by their field's `id`: kept on this machine as they are
 * typed, until the setter is given undefined, so no refresh, visit elsewhere or restart loses them.
 */
export const useKeptText = (pr: PrRef, id: string, initial = '') => {
  const [text, keep] = useProfileKept<string>('pr-text', `${prKey(pr)}.${id}`, initial);
  return [text, keep] as const;
};

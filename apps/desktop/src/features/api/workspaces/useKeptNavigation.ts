import { useCommand } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';
import { useProfileKeptLive } from '@/lib/profileKept';
import type { Navigation } from './navigation';

/** Navigation kept per profile and machine, so opening a tab needs no save and writes no revision. */
export function useKeptNavigation() {
  const { machine } = usePlace();
  const profile = useCommand('profile.get');
  const [kept, change] = useProfileKeptLive<Navigation>(
    'api',
    `navigation.${JSON.stringify([machine])}`,
    {},
  );
  return {
    kept,
    keep: (next: Navigation) => change(() => next),
    // Without a profile nothing is kept, and the library still opens.
    ready: !!(profile.data || profile.error),
  };
}

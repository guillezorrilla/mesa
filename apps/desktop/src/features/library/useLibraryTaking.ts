import { useEffect } from 'react';
import { useCall } from '@/lib/calls/useCommand';

const EVERY_MS = 5 * 60_000;

/**
 * Has Mesa look for a new version of the profile's Company library while the app is open: once after
 * start, then every 5 minutes. Without a library it asks no host. A failure shows in Doctor, not as
 * an alert at each look.
 */
export function useLibraryTaking() {
  const call = useCall();
  useEffect(() => {
    const take = () => void call('library.take');
    take();
    const timer = window.setInterval(take, EVERY_MS);
    return () => window.clearInterval(timer);
  }, [call]);
}

import type { SharedSummary } from '@mesa/core';
import { isShareLink } from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { useCall } from '@/lib/useCommand';

/**
 * What the share `link` names holds, read once the link is whole. Kept only while the dialog shows
 * it: the link has the share's key, so it goes to no cache (useCommand keeps its arguments).
 */
export function useSharedSummary(link: string) {
  const call = useCall();
  const [read, setRead] = useState<{ link: string; shared?: SharedSummary; error?: string }>();
  const whole = isShareLink(link);
  useEffect(() => {
    if (!whole) return;
    let current = true;
    void call('share.read', { link }).then((result) => {
      if (!current) return;
      setRead(result.ok ? { link, shared: result.data } : { link, error: result.error.message });
    });
    return () => {
      current = false;
    };
  }, [call, link, whole]);
  const mine = whole && read?.link === link ? read : undefined;
  return { shared: mine?.shared, error: mine?.error, reading: whole && !mine };
}

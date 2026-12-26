import type { SharedSummary } from '@mesa/core';
import { isShareLink } from '@mesa/core/browser';
import { useEffect, useState } from 'react';
import { type CommandError, useCall } from '@/lib/calls/useCommand';

type Read = {
  link: string;
  host?: string;
  turn: number;
  shared?: SharedSummary;
  error?: CommandError;
  /** It is in someone's own bucket at this host, which is asked nothing before the person agrees. */
  asks?: string;
};

/**
 * What the share `link` names holds, read once the link is whole. Kept only while the dialog shows
 * it: the link has the share's key, so it goes to no cache (useCommand keeps its arguments).
 * `agree` lets it be read from the host it `asks` about, for this link alone; `again` reads it anew,
 * against the projects this Mac has now.
 */
export function useSharedSummary(link: string) {
  const call = useCall();
  const [read, setRead] = useState<Read>();
  const [turn, setTurn] = useState(0);
  const [agreed, setAgreed] = useState<{ link: string; host: string }>();
  const whole = isShareLink(link);
  const host = agreed?.link === link ? agreed.host : undefined;
  useEffect(() => {
    if (!whole) return;
    let current = true;
    void call('share.read', { link, host }).then((result) => {
      if (!current) return;
      if (result.ok) return setRead({ link, host, turn, shared: result.data });
      const details = result.error.details as { reason?: string; host?: string } | undefined;
      const asks = !host && details?.reason === 'own_bucket' ? details.host : undefined;
      setRead({ link, host, turn, asks, error: asks ? undefined : result.error });
    });
    return () => {
      current = false;
    };
  }, [call, link, host, whole, turn]);
  const fresh = read?.link === link && read.host === host && read.turn === turn;
  const mine = whole && fresh ? read : undefined;
  return {
    whole,
    shared: mine?.shared,
    error: mine?.error,
    asks: mine?.asks,
    host,
    agree: () => mine?.asks && setAgreed({ link, host: mine.asks }),
    again: () => setTurn((now) => now + 1),
  };
}

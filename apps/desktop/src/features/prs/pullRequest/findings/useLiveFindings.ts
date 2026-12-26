import type { TreeRow } from '@mesa/core';
import { reviewing } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useRef } from 'react';
import type { PrRef } from '@/lib/client/projects/prs';
import { useEvery } from '@/lib/time/useEvery';
import { reviewSessionsOf } from '../../reviewSessions';

const EVERY_MS = 10_000;

/** Reads the pull request again while a review session writes on it, and once more when it is through. */
export function useLiveFindings(pr: PrRef, sessions: readonly TreeRow[], read: () => unknown) {
  const running = reviewSessionsOf(sessions, pr).all.some(reviewing);
  useEvery(read, running ? EVERY_MS : undefined);
  const was = useRef(running);
  const last = useEffectEvent(() => void read());
  useEffect(() => {
    if (was.current && !running) last();
    was.current = running;
  }, [running]);
}

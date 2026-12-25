import type { ReviewMode } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useRun } from '@/lib/calls/useCommand';
import type { PrRef } from '@/lib/client/projects/prs';
import { useNavigate } from '@/lib/window/useNavigate';
import { useUsualReview } from './useUsualReview';

/** What is said when the review found running leaves its comments the other way. */
const RUNNING: Record<ReviewMode, string> = {
  drafts: 'A drafts review of this PR is running, so its comments are not posted.',
  post: 'A review of this PR that posts its comments is running, so they are not left as drafts.',
};

/**
 * Starts a review session on the PR, or finds the one running: one `mesa prs start`, which reads
 * the PR (with my last comments on a re-review) and checks out its head. Then it opens the session,
 * saying when the one already running leaves its comments the other way than was asked.
 */
export function useStartReview(ref: PrRef) {
  const run = useRun();
  const navigate = useNavigate();
  const toast = useToast();
  const { usual, save } = useUsualReview(ref.project);
  const [starting, setStarting] = useState(false);
  const [session, setSession] = useState<string>();
  const [note, setNote] = useState<string>();
  /** `always` first keeps `mode` as the project's usual one. */
  const start = async (mode: ReviewMode, always: boolean) => {
    setSession(undefined);
    setNote(undefined);
    setStarting(true);
    if (always) await save(mode);
    const started = await run('prs.start', { ...ref, mode });
    if (started?.existing && started.mode !== mode) setNote(RUNNING[started.mode]);
    if (started) setSession(started.session);
    setStarting(false);
  };
  const open = (id: string) => navigate?.({ kind: 'session', id });
  // Only while it still shows: a person who went elsewhere meanwhile stays there.
  const started = useEffectEvent((id: string) => {
    if (note) toast(note);
    open(id);
  });
  useEffect(() => {
    if (session) started(session);
  }, [session]);
  return { usual, starting, start, open };
}

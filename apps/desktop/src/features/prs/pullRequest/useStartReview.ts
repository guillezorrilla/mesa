import type { SessionReview } from '@mesa/core';
import { useState } from 'react';
import { runSteps, type StartStep } from '@/lib/calls/runSteps';
import { useRun } from '@/lib/calls/useCommand';
import type { PrRef } from '@/lib/client/projects/prs';

/**
 * Starts a review session on the PR, or finds the one running: one `mesa prs start`, which reads
 * the PR (with my last comments on a re-review), checks out its head and opens the session.
 * `steps` is what StartProgress shows; it opens `session` on its own once done. `note` says when
 * posting was asked but a drafts review was already running, so it will not post.
 */
export function useStartReview(ref: PrRef) {
  const run = useRun();
  const [steps, setSteps] = useState<StartStep[]>();
  const [session, setSession] = useState<string>();
  const [note, setNote] = useState<string>();
  /** Starts the review as `label` says the one step does. */
  const start = (mode: SessionReview['mode'], label: string) => {
    setSession(undefined);
    setNote(undefined);
    return runSteps(
      [
        {
          label,
          run: async () => {
            const started = await run('prs.start', { ...ref, mode });
            if (started?.existing && mode === 'post' && started.mode === 'drafts')
              setNote('A drafts review of this PR is running, so its comments are not posted.');
            if (started) setSession(started.session);
            return started;
          },
        },
      ],
      setSteps,
    );
  };
  return { steps, session, note, start, reset: () => setSteps(undefined) };
}

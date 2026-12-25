import type { PrDetail, TreeRow } from '@mesa/core';
import { reviewing } from '@mesa/core/browser';
import { Button } from '@/components/ui/button';
import { useNavigate } from '@/lib/window/useNavigate';
import { reviewSessionsOf } from '../reviewSessions';
import { MergeButton } from './MergeButton';
import { StartReview } from './start/StartReview';
import type { PrActs } from './usePrActs';

// The states a review session can be started from.
const ROUND: Partial<Record<PrDetail['bucket'], 'first' | 'next'>> = {
  need: 'first',
  updated: 'next',
  waiting: 'next',
};

/** The head's buttons: start a review or open the one there is, and merge. */
export function PrActions(props: {
  pr: PrDetail;
  acts: PrActs;
  sessions: readonly TreeRow[];
  /** The project's agent: only Claude review sessions may post (#803's guard). */
  agent: string | null | undefined;
}) {
  const { pr, acts } = props;
  const navigate = useNavigate();
  const { live } = reviewSessionsOf(props.sessions, pr);
  const round = ROUND[pr.bucket];
  // An idle round the author has news since is not opened as is: Re-review asks prs start, which
  // opens it again on the same head or starts the next round on the new one.
  const opened = live && (reviewing(live) || pr.bucket !== 'updated') ? live.id : undefined;
  return (
    <>
      {round ? (
        <StartReview
          pr={pr}
          round={round}
          live={opened}
          agent={props.agent}
          variant={pr.bucket === 'waiting' && !opened ? 'outline' : 'default'}
        />
      ) : (
        opened && (
          <Button
            size="sm"
            data-testid="open-review"
            onClick={() => navigate?.({ kind: 'session', id: opened })}
          >
            Open review
          </Button>
        )
      )}
      {/* Merging goes through gh; while auto-merge is on, its line has Cancel instead. */}
      {pr.state === 'open' && pr.provider === 'github' && !pr.autoMerge && (
        <MergeButton pr={pr} onMerge={acts.merge} />
      )}
    </>
  );
}

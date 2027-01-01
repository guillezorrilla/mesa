import type { PrDetail, TreeRow } from '@mesa/core';
import { reviewing } from '@mesa/core/browser';
import { Button } from '@/components/ui/button';
import { useSendToBot } from '@/features/bots/send/useSendToBot';
import { useNavigate } from '@/lib/window/useNavigate';
import { MergeButton } from '../merge/MergeButton';
import { reviewSessionsOf } from '../reviewSessions';
import { OpenReviewButton } from '../start/OpenReviewButton';
import type { ReviewRound } from '../start/ReviewStartButton';
import { StartReview } from '../start/StartReview';
import { myDrafts } from './drafts';
import { answerStands } from './myAnswer';
import type { PrActs } from './usePrActs';

// The states a review session can be started from.
const ROUND: Partial<Record<PrDetail['bucket'], ReviewRound>> = {
  need: 'first',
  updated: 'next',
  waiting: 'next',
};

/** The head's buttons: start a review or open the one there is, merge, and finish my own. */
export function PrActions(props: {
  pr: PrDetail;
  acts: PrActs;
  sessions: readonly TreeRow[];
  /** The project's agent: only Claude review sessions may post (#803's guard). */
  agent: string | null | undefined;
  /** Opens Finish review. */
  onFinish: () => void;
}) {
  const { pr, acts } = props;
  const navigate = useNavigate();
  const send = useSendToBot({ task: pr.url, called: `#${pr.number}` });
  const mine = myDrafts(pr).length;
  // With nothing new from the author and nothing of mine to send, no answer is due.
  const settled = mine === 0 && (pr.mine || answerStands(pr));
  const { live } = reviewSessionsOf(props.sessions, pr);
  const round = ROUND[pr.bucket];
  // An idle round the author has news since is not opened as is: Re-review asks prs start, which
  // opens it again on the same head or starts the next round on the new one.
  const opened = live && (reviewing(live) || pr.bucket !== 'updated') ? live.id : undefined;
  return (
    <>
      {acts.kept && (
        <span role="status" className="text-muted-foreground text-xs">
          Refreshing...
        </span>
      )}
      {round ? (
        <StartReview pr={pr} round={round} live={opened} agent={props.agent} variant="outline" />
      ) : opened ? (
        <OpenReviewButton
          variant="outline"
          onOpen={() => navigate?.({ kind: 'session', id: opened })}
          more={send?.item}
        />
      ) : (
        send && (
          <Button size="sm" variant="outline" onClick={send.open}>
            Send to bot...
          </Button>
        )
      )}
      {!round && send?.dialog}
      {/* Where the permission did not read the provider decides; while auto-merge is on, its line has Cancel. */}
      {pr.state === 'open' && pr.mayMerge !== false && !pr.autoMerge && (
        <MergeButton pr={pr} disabled={acts.kept} onMerge={acts.merge} />
      )}
      {(pr.state === 'open' || pr.drafts.length > 0) && (
        <Button
          size="sm"
          variant={settled ? 'outline' : 'default'}
          data-testid="finish-review"
          disabled={acts.kept}
          onClick={props.onFinish}
        >
          {pr.mine ? 'Send comments' : settled ? 'Change my answer' : 'Finish review'}
          {mine > 0 && (
            <span className="rounded-full bg-primary-foreground/15 px-1.5 text-xs tabular-nums">
              {mine}
              <span className="sr-only"> of your drafts to send</span>
            </span>
          )}
        </Button>
      )}
    </>
  );
}

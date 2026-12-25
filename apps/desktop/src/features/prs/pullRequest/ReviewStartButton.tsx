import type { SessionReview } from '@mesa/core';
import { Play } from 'lucide-react';
import { SplitButton } from '@/components/controls/SplitButton';
import { Button } from '@/components/ui/button';
import { ReviewModeMenu } from './ReviewModeMenu';

type Mode = SessionReview['mode'];

const FACE = {
  first: { drafts: 'Start review', post: 'Review and post' },
  next: { drafts: 'Re-review', post: 'Re-review and post' },
} as const;

/**
 * Starts a review as the project usually does, which its face says, or the way picked in its menu.
 * While a review of the PR runs, it opens that session instead.
 */
export function ReviewStartButton(props: {
  /** My first review of the PR, or a next round. */
  round: keyof typeof FACE;
  /** The live review session of this PR, if one runs. */
  live?: string;
  /** What the project's reviews usually do; undefined while it is read. */
  usual?: Mode;
  /** The provider's name. */
  host: string;
  /** Why posting is off (only Claude review sessions may post); none when it is offered. */
  noPost?: string;
  /** `always` also keeps `mode` as the project's usual one. */
  onStart: (mode: Mode, always: boolean) => void;
  onOpen: (session: string) => void;
}) {
  const { live, usual } = props;
  if (live)
    return (
      <Button size="sm" data-testid="open-review" onClick={() => props.onOpen(live)}>
        Open review
      </Button>
    );
  return (
    <SplitButton
      testId="start-review"
      menuTestId="review-mode"
      menuLabel="How to leave the review's comments"
      blocked={!usual}
      onClick={() => usual && props.onStart(usual, false)}
      menu={
        <ReviewModeMenu
          usual={usual}
          host={props.host}
          noPost={props.noPost}
          onPick={props.onStart}
        />
      }
    >
      <Play aria-hidden />
      {FACE[props.round][usual ?? 'drafts']}
    </SplitButton>
  );
}

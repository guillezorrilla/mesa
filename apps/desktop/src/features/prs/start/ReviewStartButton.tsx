import type { ReviewMode } from '@mesa/core';
import { Play } from 'lucide-react';
import type { ReactNode } from 'react';
import { SplitButton } from '@/components/controls/SplitButton';
import { OpenReviewButton } from './OpenReviewButton';
import { ReviewModeMenu } from './ReviewModeMenu';

const FACE = {
  first: { drafts: 'Start review', post: 'Review and post' },
  next: { drafts: 'Re-review', post: 'Re-review and post' },
} as const;
/** My first review of a pull request, or a next one. */
export type ReviewRound = keyof typeof FACE;

/**
 * Starts a review as the project usually does, which its face says, or the way picked in its menu.
 * While a review of the PR runs, it opens that session instead.
 */
export function ReviewStartButton(props: {
  round: ReviewRound;
  /** The live review session of this PR, if one runs. */
  live?: string;
  /** What the project's reviews usually do; undefined while it is read. */
  usual?: ReviewMode;
  /** The provider's name. */
  host: string;
  /** Why posting is off (only Claude review sessions may post); none when it is offered. */
  noPost?: string;
  /** `always` also keeps `mode` as the project's usual one. */
  onStart: (mode: ReviewMode, always: boolean) => void;
  onOpen: (session: string) => void;
  /** Quieter where it is not the first thing to do, as in a list's rows. */
  variant?: 'default' | 'outline';
  /** Its words alone, where every row has a button. */
  noIcon?: boolean;
  /** What else its menu offers. */
  more?: ReactNode;
}) {
  const { live, usual, variant } = props;
  if (live)
    return (
      <OpenReviewButton variant={variant} onOpen={() => props.onOpen(live)} more={props.more} />
    );
  return (
    <SplitButton
      testId="start-review"
      menuTestId="review-mode"
      menuLabel="How to leave the review's comments"
      variant={variant}
      blocked={!usual}
      onClick={() => usual && props.onStart(usual, false)}
      menu={
        <ReviewModeMenu
          usual={usual}
          host={props.host}
          noPost={props.noPost}
          onPick={props.onStart}
          more={props.more}
        />
      }
    >
      {!props.noIcon && <Play aria-hidden />}
      {FACE[props.round][usual ?? 'drafts']}
    </SplitButton>
  );
}

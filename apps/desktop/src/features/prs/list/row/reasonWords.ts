import type { PrRow } from '@mesa/core';
import { agentLabel, counted } from '@mesa/core/browser';
import {
  Bot,
  CircleCheck,
  CircleX,
  Clock,
  Eye,
  GitMerge,
  History,
  type LucideIcon,
  MessageSquare,
  SquarePen,
} from 'lucide-react';
import { failWords } from '../../checks/failingChecks';
import type { RowReview } from '../../reviewSessions';
import { I_SAID } from '../../verdictWords';

/** Why a row is in the queue, in words, with its icon and colour. */
type Reason = { text: string; icon: LucideIcon; tone: string };

const NEWS = 'text-state-waiting';
const AGENT = 'text-state-working';
const GOOD = 'text-state-idle';
const QUIET = 'text-muted-foreground';

/** My approval, and what keeps the pull request from being ready. */
function approved({ checks, mayMerge }: PrRow) {
  if (checks?.state === 'failing' && checks.failing > 0)
    return `${I_SAID.approved}, and ${failWords(checks.failing)}`;
  if (checks?.state === 'failing') return `${I_SAID.approved}, and its checks fail`;
  if (checks?.state === 'pending') return `${I_SAID.approved}, and its checks are running`;
  if (mayMerge === false) return `${I_SAID.approved}, and you may not merge it`;
  // Core holds it back from ready only for a fact the provider did not give.
  return `${I_SAID.approved}, but not all of its state is known`;
}

/** "Sam pushed 2 commits, 2 of your 3 comments resolved". */
function pushed({ author, since }: PrRow) {
  const commits = `${author} pushed ${counted(since.commits, 'commit')}`;
  if (!since.threads) return commits;
  return `${commits}, ${since.resolved} of your ${counted(since.threads, 'comment')} resolved`;
}

/** Where one of mine stands, in place of what I said of someone else's. */
const YOURS: Partial<Record<PrRow['reason'], Reason>> = {
  changes: { text: 'Changes asked for', icon: SquarePen, tone: NEWS },
  approved: { text: 'Approved', icon: CircleCheck, tone: GOOD },
};

/** The words of each reason code of `mesa prs`; the code itself is decided in core. */
const WORDS: Record<PrRow['reason'], (pr: PrRow, review?: RowReview) => Reason> = {
  unsent: (pr, review) => {
    if (!pr.undecided)
      return {
        text: `${counted(pr.unsent ?? 0, 'draft')} you have not sent`,
        icon: SquarePen,
        tone: NEWS,
      };
    const by = review ? `${agentLabel(review.agent)} reviewed it, ` : '';
    return {
      text: `${by}${counted(pr.undecided, 'finding')} to decide on`,
      icon: Bot,
      tone: AGENT,
    };
  },
  // The author wrote, but an answer in a thread of mine can be anyone's.
  replies: ({ author, threads }) => ({
    text: threads?.replied
      ? `${author} replied, ${threads.replied} of your comments answered`
      : `${author} replied`,
    icon: MessageSquare,
    tone: NEWS,
  }),
  updated: (pr) => ({ text: pushed(pr), icon: History, tone: NEWS }),
  asked: (pr) => ({ text: `${pr.author} asked for your review`, icon: Eye, tone: QUIET }),
  approved: (pr) =>
    pr.turn === 'ready'
      ? {
          text: `${I_SAID.approved} and ${pr.checks?.state === 'none' ? 'it has no checks' : 'every check passes'}`,
          icon: CircleCheck,
          tone: GOOD,
        }
      : { text: approved(pr), icon: Clock, tone: QUIET },
  changes: () => ({ text: `${I_SAID.changes}, nothing new since`, icon: Clock, tone: QUIET }),
  commented: () => ({ text: `${I_SAID.commented}, nothing new since`, icon: Clock, tone: QUIET }),
  comments: ({ threads }) => ({
    text: counted(threads?.open ?? 0, 'open comment'),
    icon: MessageSquare,
    tone: NEWS,
  }),
  unreviewed: () => ({ text: 'Waiting for a review', icon: Clock, tone: QUIET }),
  conflict: ({ verdict }) => ({
    text: verdict
      ? `${I_SAID[verdict]}, and it conflicts with its base`
      : 'It conflicts with its base',
    icon: CircleX,
    tone: QUIET,
  }),
  draft: ({ author }) => ({ text: `${author} still has it as a draft`, icon: Clock, tone: QUIET }),
  other: () => ({ text: 'Your review is not asked for', icon: Eye, tone: QUIET }),
  merged: ({ verdict }) => ({
    text: verdict ? I_SAID[verdict] : 'It was merged',
    icon: GitMerge,
    tone: QUIET,
  }),
  closed: ({ verdict }) => ({
    text: verdict ? `${I_SAID[verdict]}, closed without a merge` : 'Closed without a merge',
    icon: CircleX,
    tone: QUIET,
  }),
};

/** Why `pr` is there: a review in progress on it, else core's reason. */
export const reasonWords = (pr: PrRow, review?: RowReview): Reason =>
  review?.running && pr.turn !== 'done'
    ? { text: `${agentLabel(review.agent)} is reading the changes`, icon: Bot, tone: AGENT }
    : (pr.turn === 'mine' && YOURS[pr.reason]) || WORDS[pr.reason](pr, review);

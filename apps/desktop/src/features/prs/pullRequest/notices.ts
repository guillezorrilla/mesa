import type { PrDetail } from '@mesa/core';
import { counted, PR_CLIS, threadProgress } from '@mesa/core/browser';
import {
  CircleCheck,
  CircleSlash,
  Clock,
  GitMerge,
  GitPullRequestDraft,
  History,
  type LucideIcon,
  SquarePen,
  TriangleAlert,
} from 'lucide-react';
import { I_SAID } from '../verdictWords';
import { nothingNew, standing } from './standing';

type Notice = {
  kind: 'merged' | 'closed' | 'draft' | 'conflict' | 'unsent' | 'news' | 'said';
  icon: LucideIcon;
  tone: string;
  text: string;
};

const QUIET = 'bg-muted/50 text-muted-foreground';
const MINE = 'bg-state-idle/10 text-state-idle';
const NEWS = 'bg-state-waiting/10 text-state-waiting';
const WRONG = 'bg-state-failed/10 text-state-failed';

/** "1 of your 2 comments resolved", by a re-review's verdicts when it gave some; none without any. */
export function progressWords(pr: PrDetail) {
  const { done, of, by } = threadProgress(pr);
  if (!of) return undefined;
  return `${done} of your ${counted(of, 'comment')} ${by === 'verdicts' ? 'addressed or partly' : 'resolved'}`;
}

/** What to know of the pull request before reading it, the most important first; often nothing. */
export function prNotices(pr: PrDetail, now: number): Notice[] {
  const notices: Notice[] = [];
  if (pr.state === 'merged')
    notices.push({ kind: 'merged', icon: GitMerge, tone: QUIET, text: 'It is merged.' });
  if (pr.state === 'closed')
    notices.push({
      kind: 'closed',
      icon: CircleSlash,
      tone: QUIET,
      text: 'It was closed without a merge.',
    });
  if (pr.state === 'open' && pr.conflict)
    notices.push({
      kind: 'conflict',
      icon: TriangleAlert,
      tone: WRONG,
      text: `It conflicts with ${pr.base}, so it cannot be merged yet.`,
    });
  if (pr.state === 'open' && pr.draft)
    notices.push({
      kind: 'draft',
      icon: GitPullRequestDraft,
      tone: QUIET,
      text: `${pr.author} still has it as a draft.`,
    });
  if (pr.drafts.length) {
    const one = pr.drafts.length === 1;
    notices.push({
      kind: 'unsent',
      icon: SquarePen,
      tone: MINE,
      text: `${counted(pr.drafts.length, 'draft comment')} ${one ? 'is' : 'are'} waiting on ${PR_CLIS[pr.provider].name}. Only you can see ${one ? 'it' : 'them'} until you finish the review.`,
    });
  }
  if (pr.bucket === 'updated') {
    const progress = progressWords(pr);
    notices.push({
      kind: 'news',
      icon: History,
      tone: NEWS,
      text: `${standing(pr, now)}${progress ? ` ${progress}.` : ''}`,
    });
  }
  // On GitHub a comment alone is no review, so it has no verdict.
  const mine = pr.verdict ?? (pr.bucket === 'waiting' ? 'commented' : undefined);
  if (pr.state === 'open' && mine && (pr.bucket === 'waiting' || pr.bucket === 'done'))
    notices.push({
      kind: 'said',
      icon: mine === 'approved' ? CircleCheck : Clock,
      tone: mine === 'approved' ? MINE : QUIET,
      text: `${I_SAID[mine]}. ${nothingNew(pr, now)}`,
    });
  return notices;
}

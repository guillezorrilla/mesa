import type { PrDetail, PrSince } from '@mesa/core';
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
import { myDrafts, undecided } from './drafts';
import { nothingNew, standing } from './standing';

export type Notice = {
  kind: 'merged' | 'closed' | 'draft' | 'conflict' | 'unsent' | 'findings' | 'news' | 'said';
  icon: LucideIcon;
  tone: string;
  text: string;
};

const QUIET = 'bg-muted/50 text-muted-foreground';
const MINE = 'bg-state-idle/10 text-state-idle';
const NEWS = 'bg-state-waiting/10 text-state-waiting';
const WRONG = 'bg-state-failed/10 text-state-failed';

/** "1 of your 2 comments resolved", by a re-review's verdicts when it gave some; none without any. */
export function progressWords({ done, of, by }: ReturnType<typeof threadProgress>) {
  if (!of) return undefined;
  return `${done} of your ${counted(of, 'comment')} ${by === 'verdicts' ? 'addressed or partly' : 'resolved'}`;
}

/** Why every change shows on a next round, when core could not tell the new ones. */
function whyAll(since?: PrSince | null) {
  if (since?.gone) return 'The commit you reviewed is gone, so these are all the changes.';
  if (since?.problem)
    return `These are all the changes, as Mesa could not compare: ${since.problem}.`;
  return undefined;
}

/** What to know of the pull request before reading it, the most important first; often nothing. */
export function prNotices(pr: PrDetail, now: number, since?: PrSince | null): Notice[] {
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
  const mine = myDrafts(pr).length;
  if (mine) {
    const one = mine === 1;
    notices.push({
      kind: 'unsent',
      icon: SquarePen,
      tone: MINE,
      text: `${counted(mine, 'draft comment')} ${one ? 'is' : 'are'} waiting on ${PR_CLIS[pr.provider].name}. Only you can see ${one ? 'it' : 'them'} until you finish the review.`,
    });
  }
  const findings = undecided(pr).length;
  if (findings)
    notices.push({
      kind: 'findings',
      icon: SquarePen,
      tone: QUIET,
      text: `${counted(findings, 'finding')} from the agent ${findings === 1 ? 'is' : 'are'} not decided yet. Only you can see ${findings === 1 ? 'it' : 'them'}.`,
    });
  // On GitHub a comment alone is no review, so it has no verdict.
  const verdict = pr.verdict ?? (pr.bucket === 'waiting' ? 'commented' : undefined);
  if (pr.bucket === 'updated' || pr.reviewed?.moved) {
    const progress = progressWords(threadProgress(pr));
    notices.push({
      kind: 'news',
      icon: History,
      tone: NEWS,
      text: [
        verdict && `${I_SAID[verdict]}.`,
        standing(pr, now, since),
        progress && `${progress}.`,
        whyAll(since),
      ]
        .filter(Boolean)
        .join(' '),
    });
  } else if (pr.state === 'open' && verdict && (pr.bucket === 'waiting' || pr.bucket === 'done'))
    notices.push({
      kind: 'said',
      icon: verdict === 'approved' ? CircleCheck : Clock,
      tone: verdict === 'approved' ? MINE : QUIET,
      text: `${I_SAID[verdict]}. ${nothingNew(pr, now)}`,
    });
  return notices;
}

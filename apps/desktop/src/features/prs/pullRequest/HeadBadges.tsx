import type { PrDetail } from '@mesa/core';
import { Badge } from '@/components/ui/badge';
import { PrStateBadge } from '../PrStateBadge';
import { MY_ANSWER } from '../verdictWords';
import { myAnswer } from './myAnswer';

/** Beside the title: what I last answered, and what keeps the pull request from being one to merge. */
export function HeadBadges({ pr }: { pr: PrDetail }) {
  const said = myAnswer(pr);
  const answer = said && MY_ANSWER[said];
  const open = pr.state === 'open';
  return (
    <>
      {answer && (
        <Badge data-testid="my-answer" className={answer.tone}>
          <answer.icon aria-hidden />
          {answer.text}
        </Badge>
      )}
      {!open && <PrStateBadge state={pr.state} />}
      {open && pr.draft && <PrStateBadge state="draft" />}
      {open && pr.conflict && (
        <Badge variant="outline" className="border-state-failed/50 text-state-failed">
          Conflicts
        </Badge>
      )}
    </>
  );
}

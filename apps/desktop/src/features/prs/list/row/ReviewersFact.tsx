import type { PrRow } from '@mesa/core';
import { Check, Clock, type LucideIcon, MessageSquare, X } from 'lucide-react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';

type Reviewer = PrRow['reviewers'][number];

const VERDICT: Record<Reviewer['verdict'], { icon: LucideIcon; tone: string; said: string }> = {
  approved: { icon: Check, tone: 'text-state-idle', said: 'approved' },
  changes: { icon: X, tone: 'text-state-failed', said: 'asked for changes' },
  commented: { icon: MessageSquare, tone: 'text-muted-foreground', said: 'commented' },
  unanswered: { icon: Clock, tone: 'text-muted-foreground', said: 'has not answered' },
};

/** How many fit; the rest are a number that names them. */
const SHOWN = 2;

const says = ({ name, verdict }: Reviewer) => `${name} ${VERDICT[verdict].said}`;

/** The reviewers besides me, each with their last verdict. */
export function ReviewersFact({ pr }: { pr: Pick<PrRow, 'reviewers' | 'reason'> }) {
  const { reviewers } = pr;
  if (reviewers.length === 0)
    return (
      <span className="text-muted-foreground">{pr.reason === 'other' ? 'None' : 'Only you'}</span>
    );
  const more = reviewers.slice(SHOWN);
  return (
    <span className="flex items-center gap-2">
      {reviewers.slice(0, SHOWN).map((reviewer) => {
        const { icon: Icon, tone } = VERDICT[reviewer.verdict];
        return (
          <span key={reviewer.name} title={says(reviewer)} className="relative">
            <span aria-hidden className="pointer-events-none">
              <PersonAvatar name={reviewer.name} className="size-6" />
            </span>
            <span
              className={`absolute -right-1.5 -bottom-1 grid size-3.5 place-items-center rounded-full bg-background ${tone}`}
            >
              <Icon aria-hidden className="size-2.5" strokeWidth={3} />
            </span>
            <span className="sr-only">{says(reviewer)}</span>
          </span>
        );
      })}
      {more.length > 0 && (
        <span title={more.map(says).join(', ')} className="text-muted-foreground text-xs">
          <span aria-hidden>+{more.length}</span>
          <span className="sr-only">{more.map(says).join(', ')}</span>
        </span>
      )}
    </span>
  );
}

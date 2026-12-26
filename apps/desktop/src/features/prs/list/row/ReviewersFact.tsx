import type { PrRow } from '@mesa/core';
import { Check, Clock, type LucideIcon, MessageSquare, X } from 'lucide-react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { VERDICT_SAID } from '../../verdictWords';

type Reviewer = PrRow['reviewers'][number];

const ICONS: Record<Reviewer['verdict'], LucideIcon> = {
  approved: Check,
  changes: X,
  commented: MessageSquare,
  unanswered: Clock,
};
const SAID = {
  ...VERDICT_SAID,
  unanswered: { text: 'Has not answered', tone: 'text-muted-foreground' },
};

/** How many fit; the rest are a number that names them. */
const SHOWN = 2;

const says = ({ name, verdict }: Reviewer) => `${name} ${SAID[verdict].text.toLowerCase()}`;

/** The reviewers besides me, each with their last verdict. */
export function ReviewersFact({ pr }: { pr: Pick<PrRow, 'reviewers' | 'reason' | 'turn'> }) {
  const { reviewers } = pr;
  if (reviewers.length === 0)
    return (
      <span className="text-muted-foreground">
        {pr.reason === 'other' || pr.turn === 'mine' ? 'None' : 'Only you'}
      </span>
    );
  const more = reviewers.slice(SHOWN);
  return (
    <span className="flex items-center gap-2">
      {reviewers.slice(0, SHOWN).map((reviewer) => {
        const Icon = ICONS[reviewer.verdict];
        return (
          <span key={reviewer.name} title={says(reviewer)} className="relative">
            <span aria-hidden className="pointer-events-none">
              <PersonAvatar name={reviewer.name} className="size-6" />
            </span>
            <span
              className={`absolute -right-1.5 -bottom-1 grid size-3.5 place-items-center rounded-full bg-background ${SAID[reviewer.verdict].tone}`}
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

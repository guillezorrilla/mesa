import type { PrDetail, PrDraft } from '@mesa/core';
import { SquarePen } from 'lucide-react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { threadOf } from '../drafts';
import type { PrNotes } from '../prNotes';
import type { PrReviewState } from '../reading/usePrReview';
import { CommentRow } from '../side/CommentRow';

/** My unsent drafts in the column, each to go to or discard. */
export function DraftsGroup(props: {
  pr: PrDetail;
  drafts: readonly PrDraft[];
  review: Pick<PrReviewState, 'canGoTo' | 'goToThread' | 'goToPlace'>;
  notes: PrNotes;
  onDiscard: (draft: PrDraft) => void;
}) {
  const { pr, drafts, review, notes } = props;
  return (
    <FoldGroup name="Your drafts" count={drafts.length}>
      <ul>
        {drafts.map((draft) => {
          const thread = threadOf(pr, draft);
          // Nothing else shows this one, so here is where it is changed.
          if (!thread && !review.canGoTo(draft))
            return <li key={draft.id}>{notes.draftCard(draft, true)}</li>;
          const go = () => (thread ? review.goToThread(thread) : review.goToPlace(draft));
          return (
            <li key={draft.id}>
              <CommentRow
                place={draft}
                face={<PersonAvatar icon={SquarePen} size="md" />}
                who="Your draft"
                body={draft.body}
                onGo={go}
              >
                <Button
                  variant="ghost"
                  size="sm"
                  className="-ml-3 text-muted-foreground"
                  onClick={() => props.onDiscard(draft)}
                >
                  Discard
                </Button>
              </CommentRow>
            </li>
          );
        })}
      </ul>
    </FoldGroup>
  );
}

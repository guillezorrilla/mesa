import type { PrDetail, PrDraft } from '@mesa/core';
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
            <li key={draft.id} className="grid justify-items-start">
              <CommentRow place={draft} who="You" body={draft.body} onGo={go} />
              <Button
                variant="ghost"
                size="xs"
                className="ml-0.5 text-muted-foreground"
                onClick={() => props.onDiscard(draft)}
              >
                Discard
              </Button>
            </li>
          );
        })}
      </ul>
    </FoldGroup>
  );
}

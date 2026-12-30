import { Bot } from 'lucide-react';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { agentWord } from '@/features/models/agentWord';
import type { PrNotes } from '../prNotes';
import type { PrReviewState } from '../reading/usePrReview';
import { CommentRow } from '../side/CommentRow';
import type { Answer } from './usePrAsks';

/** The agent's answers to me in the column, each to go to, or whole where the diff has no place. */
export function AnswersGroup(props: {
  answers: readonly Answer[];
  review: Pick<PrReviewState, 'canGoTo' | 'goToPlace'>;
  notes: PrNotes;
}) {
  const { answers, review, notes } = props;
  return (
    <FoldGroup name="Answers to you" count={answers.length}>
      <ul>
        {answers.map((answer) => (
          <li key={answer.id}>
            {review.canGoTo(answer.place) ? (
              <CommentRow
                place={answer.place}
                face={<PersonAvatar icon={Bot} size="md" />}
                who={agentWord(answer.agent)}
                body={answer.question}
                onGo={() => review.goToPlace(answer.place)}
              />
            ) : (
              notes.answerCard(answer, true)
            )}
          </li>
        ))}
      </ul>
    </FoldGroup>
  );
}

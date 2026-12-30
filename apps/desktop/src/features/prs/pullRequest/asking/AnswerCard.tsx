import { Bot } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { agentWord } from '@/features/models/agentWord';
import { NoteButtons } from '../cards/NoteButtons';
import { NoteCard } from '../cards/NoteCard';
import { SaidText } from '../cards/SaidText';
import type { Answer } from './usePrAsks';

/** The agent's answer on the lines I asked about. */
export function AnswerCard(props: {
  answer: Answer;
  /** Where it is, when nothing around it says so. */
  placed?: boolean;
  /** Opens it as a comment of mine on the same lines. */
  onUse: () => void;
  /** Opens the field of a follow-up; none once the lines may be others. */
  onFollowUp?: () => void;
  /** That field, while it is open. */
  followUp?: ReactNode;
  onClose: () => void;
}) {
  const { place, question, answer, agent, earlier = [] } = props.answer;
  return (
    <NoteCard
      name="Answer"
      place={place}
      placed={props.placed}
      look="agent"
      icon={Bot}
      title={`${agentWord(agent)} answered`}
      end={<span className="pr-2">Only you see it</span>}
    >
      <ol className="grid gap-4">
        {[...earlier, { question, answer, agent }].map((turn, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: turns are only added at the end
          <li key={i}>
            <div className="mb-3 border-l-2 pl-3">
              <SaidText text={turn.question} />
            </div>
            {turn.agent !== agent && (
              <p className="mb-1 text-muted-foreground text-xs">{agentWord(turn.agent)}</p>
            )}
            <SaidText text={turn.answer} />
          </li>
        ))}
      </ol>
      {place.outdated && (
        <p className="mt-2 text-muted-foreground text-xs">The branch changed since you asked.</p>
      )}
      {props.followUp && <div className="mt-3">{props.followUp}</div>}
      <NoteButtons>
        {props.onFollowUp && (
          <Button size="sm" variant="outline" onClick={props.onFollowUp}>
            Ask a follow-up
          </Button>
        )}
        <Button size="sm" variant="outline" onClick={props.onUse}>
          Use as my comment
        </Button>
        <Button size="sm" variant="ghost" className="text-muted-foreground" onClick={props.onClose}>
          Close
        </Button>
      </NoteButtons>
    </NoteCard>
  );
}

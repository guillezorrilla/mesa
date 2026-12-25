import { Bot } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { NoteButtons } from '../threads/NoteButtons';
import { NoteCard } from '../threads/NoteCard';
import { SaidText } from '../threads/SaidText';
import { agentWord } from './agentWord';
import type { Answer } from './usePrAsks';

/** The agent's answer on the lines I asked about. */
export function AnswerCard(props: {
  answer: Answer;
  /** Where it is, when nothing around it says so. */
  placed?: boolean;
  /** Opens it as a comment of mine on the same lines. */
  onUse: () => void;
  onClose: () => void;
}) {
  const { place, question, answer, agent } = props.answer;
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
      <div className="mb-3 border-l-2 pl-3 opacity-80">
        <SaidText text={question} />
      </div>
      <SaidText text={answer} />
      {place.outdated && (
        <p className="mt-2 text-muted-foreground text-xs">The branch changed since you asked.</p>
      )}
      <NoteButtons>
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

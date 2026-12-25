import type { PrDetail, PrDraft } from '@mesa/core';
import { Bot } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { lineLabel } from '@/features/git/diff/notes/lineLabel';
import type { Finding } from '../drafts';
import { NoteButtons } from '../threads/NoteButtons';
import { NoteCard } from '../threads/NoteCard';
import { SaidText } from '../threads/SaidText';
import type { PrActs } from '../usePrActs';
import { EditField } from '../writing/EditField';
import { editId, type PrWriting } from '../writing/usePrWriting';

/** Why a held one is on no line, when the branch moved under it. */
const movedWords = ({ from, line, side }: Finding) =>
  line === null
    ? 'The branch changed since.'
    : `The branch changed since, so ${lineLabel(from ?? line, line, side ?? 'new').toLowerCase()} may be other code now.`;

/** What the agent found: how sure it is, its words, and the three ways to decide on it. */
export function FindingCard(props: {
  pr: PrDetail;
  acts: Pick<PrActs, 'editDraft' | 'keep' | 'keeping'>;
  writing: PrWriting;
  finding: Finding;
  /** Who found it. */
  who: string;
  /** The one last gone to. */
  selected?: boolean;
  /** In the card of the thread it answers, rather than on its own. */
  inThread?: boolean;
  /** Where it is, when nothing around it says so. */
  placed?: boolean;
  onDiscard: (draft: PrDraft) => void;
}) {
  const { finding, acts, writing } = props;
  const { score } = finding.finding;
  const id = editId(finding.id);
  if (writing.isOpen(id)) return <EditField {...props} draft={finding} />;
  return (
    <NoteCard
      name="Finding"
      place={finding}
      placed={props.placed}
      look="agent"
      icon={Bot}
      title={`${props.who} found this`}
      end={score !== null && <span className="pr-2 tabular-nums">sure {score} of 10</span>}
      selected={props.selected}
      inThread={props.inThread}
    >
      <SaidText text={finding.body} />
      {finding.held && (
        <p className="mt-2 text-muted-foreground text-xs">
          Not sent with your last review, so it is only in Mesa.{' '}
          {finding.outdated && movedWords(finding)}
        </p>
      )}
      <NoteButtons>
        <Button size="sm" disabled={acts.keeping} onClick={() => acts.keep([finding])}>
          Keep as my comment
        </Button>
        <Button
          size="sm"
          variant="outline"
          disabled={acts.keeping}
          onClick={() => writing.open(id)}
        >
          Edit
        </Button>
        <Button
          size="sm"
          variant="ghost"
          className="text-muted-foreground"
          disabled={acts.keeping}
          onClick={() => props.onDiscard(finding)}
        >
          Discard
        </Button>
      </NoteButtons>
    </NoteCard>
  );
}

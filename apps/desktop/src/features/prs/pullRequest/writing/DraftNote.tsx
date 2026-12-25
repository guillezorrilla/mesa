import type { PrDetail, PrDraft } from '@mesa/core';
import { Pencil, SquarePen, Trash2 } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { NoteCard } from '../cards/NoteCard';
import { SaidText } from '../cards/SaidText';
import type { PrActs } from '../usePrActs';
import { EditField } from './EditField';
import { editId, type PrWriting } from './usePrWriting';

/** A draft of mine: that only I see it, its words, and the ways to change and discard it. */
export function DraftNote(props: {
  pr: PrDetail;
  acts: Pick<PrActs, 'editDraft'>;
  writing: PrWriting;
  draft: PrDraft;
  /** In its thread's card, rather than on its own. */
  inThread?: boolean;
  /** The one last gone to. */
  selected?: boolean;
  /** Where it is, when nothing around it says so. */
  placed?: boolean;
  onDiscard: (draft: PrDraft) => void;
}) {
  const { draft, writing } = props;
  const id = editId(draft.id);
  if (writing.isOpen(id)) return <EditField {...props} />;
  return (
    <NoteCard
      name="Your draft"
      place={draft}
      placed={props.placed}
      selected={props.selected}
      look="draft"
      icon={SquarePen}
      title="Your draft"
      end={
        <>
          <span className="mr-1">Only you see it</span>
          <IconButton label="Edit draft" icon={Pencil} onClick={() => writing.open(id)} />
          <IconButton label="Discard draft" icon={Trash2} onClick={() => props.onDiscard(draft)} />
        </>
      }
      inThread={props.inThread}
    >
      <SaidText text={draft.body} />
    </NoteCard>
  );
}

import type { PrDetail, PrDraft } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { shortPlace } from '../threads/threadPlace';
import type { PrActs } from '../usePrActs';
import { editId, type PrWriting } from './usePrWriting';
import { WritingField } from './WritingField';

/** A draft of mine: that only I see it, its words, and the ways to change and discard it. */
export function DraftNote(props: {
  pr: PrDetail;
  acts: Pick<PrActs, 'editDraft'>;
  writing: PrWriting;
  draft: PrDraft;
  /** On its own, rather than in its thread's card. */
  card?: boolean;
  /** Where it is, when nothing around it says so. */
  placed?: boolean;
  onDiscard: (draft: PrDraft) => void;
}) {
  const { draft, writing } = props;
  const id = editId(draft.id);
  if (writing.isOpen(id))
    return (
      <WritingField
        pr={props.pr}
        id={id}
        name={`Edit draft on ${shortPlace(draft)}`}
        label="Edit your draft"
        placeholder="Your comment"
        initial={draft.body}
        save="Save draft"
        focus={writing.fresh === id}
        onSave={(text) => props.acts.editDraft(draft.id, text)}
        onClose={() => writing.close(id)}
      />
    );
  return (
    <article
      aria-label={`Your draft, ${shortPlace(draft)}`}
      className={cn(
        props.card && 'my-1.5 max-w-3xl rounded-md border bg-background px-3 pt-1.5 pb-3 font-sans',
      )}
    >
      <div className="flex items-center gap-2">
        {props.placed && (
          <span className="min-w-0 truncate font-mono text-muted-foreground text-xs">
            {shortPlace(draft)}
          </span>
        )}
        <span className="shrink-0 font-medium text-[13px]">You</span>
        <span className="min-w-0 flex-1 truncate text-state-idle text-xs">
          Draft, only you see it
        </span>
        <span className="-mr-1.5 flex shrink-0 text-muted-foreground">
          <Button variant="ghost" size="xs" onClick={() => writing.open(id)}>
            Edit
          </Button>
          <Button variant="ghost" size="xs" onClick={() => props.onDiscard(draft)}>
            Discard
          </Button>
        </span>
      </div>
      <p className="mt-0.5 whitespace-pre-wrap break-words text-sm leading-relaxed">{draft.body}</p>
    </article>
  );
}

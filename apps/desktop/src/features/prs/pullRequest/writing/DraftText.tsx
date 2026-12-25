import type { PrDraft } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { shortPlace } from '../threads/threadPlace';

/** A draft of mine: that only I see it, its words, and what can be done with it. */
export function DraftText(props: {
  draft: PrDraft;
  /** Where it is, when nothing around it says so. */
  placed?: boolean;
  onEdit: () => void;
  onDiscard: () => void;
}) {
  const { draft } = props;
  return (
    <div>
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
          <Button variant="ghost" size="xs" onClick={props.onEdit}>
            Edit
          </Button>
          <Button variant="ghost" size="xs" onClick={props.onDiscard}>
            Discard
          </Button>
        </span>
      </div>
      <p className="mt-0.5 whitespace-pre-wrap break-words text-sm leading-relaxed">{draft.body}</p>
    </div>
  );
}

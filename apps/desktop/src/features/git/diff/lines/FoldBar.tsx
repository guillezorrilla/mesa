import { counted } from '@mesa/core/browser';
import { ChevronDown, ChevronsUpDown, ChevronUp } from 'lucide-react';

/** Unchanged lines that are folded, opened with a click; `edge`: at the file's start or end. */
export function FoldBar(props: { lines: number; edge?: 'top' | 'bottom'; onOpen: () => void }) {
  const Icon =
    props.edge === 'top' ? ChevronUp : props.edge === 'bottom' ? ChevronDown : ChevronsUpDown;
  return (
    <button
      type="button"
      className="col-span-full flex items-center gap-3 border-y border-border/60 bg-muted/50 py-0.5 pl-4 text-left font-sans text-xs text-muted-foreground hover:bg-accent hover:text-foreground"
      onClick={props.onOpen}
    >
      <Icon aria-hidden className="size-3.5" />
      <span>{counted(props.lines, 'unmodified line')}</span>
    </button>
  );
}

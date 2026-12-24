import { ArrowDown, ArrowUp, X } from 'lucide-react';
import type { ReactNode, RefObject } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Input } from '@/components/ui/input';

/** The bar that finds in what is shown under it: the words, where the match is, and the way on. */
export function FindBar(props: {
  inputRef: RefObject<HTMLInputElement | null>;
  query: string;
  onQuery: (query: string) => void;
  /** The switches in the field. */
  flags: ReactNode;
  /** The words are no regular expression. */
  invalid: boolean;
  position?: string;
  onNext: () => void;
  onPrevious: () => void;
  onClose: () => void;
}) {
  return (
    <search className="absolute top-2 right-4 z-10 flex items-center gap-0.5 rounded-md border bg-popover p-1 text-popover-foreground shadow-md">
      <div className="relative">
        <Input
          ref={props.inputRef}
          autoFocus
          size="sm"
          aria-label="Find in the terminal"
          aria-invalid={props.invalid}
          placeholder="Find"
          className="h-7 w-60 pr-14"
          value={props.query}
          onChange={(event) => props.onQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
            event.preventDefault();
            if (event.shiftKey) props.onPrevious();
            else props.onNext();
          }}
        />
        <div className="absolute inset-y-0 right-0.5 flex items-center gap-0.5">{props.flags}</div>
      </div>
      <span
        role="status"
        className="min-w-20 px-1.5 text-center text-xs text-muted-foreground tabular-nums"
      >
        {props.invalid ? 'Not an expression' : props.position}
      </span>
      <IconButton
        size="icon-xs"
        label="Previous match"
        icon={ArrowUp}
        disabled={!props.position}
        onClick={props.onPrevious}
      />
      <IconButton
        size="icon-xs"
        label="Next match"
        icon={ArrowDown}
        disabled={!props.position}
        onClick={props.onNext}
      />
      <IconButton size="icon-xs" label="Close find" icon={X} onClick={props.onClose} />
    </search>
  );
}

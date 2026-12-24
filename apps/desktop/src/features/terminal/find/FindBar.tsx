import { ArrowDown, ArrowUp, X } from 'lucide-react';
import type { RefObject } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SearchFlags } from '@/components/controls/SearchFlags';
import { Input } from '@/components/ui/input';
import type { useTerminalFind } from './useTerminalFind';

/** The bar that finds in what is shown under it: the words, where the match is, and the way on. */
export function FindBar(props: {
  inputRef: RefObject<HTMLInputElement | null>;
  find: Omit<ReturnType<typeof useTerminalFind>, 'host'>;
  onClose: () => void;
}) {
  const { inputRef, find } = props;
  return (
    <search className="absolute top-2 right-4 z-10 flex items-center gap-0.5 rounded-md border bg-popover p-1 text-popover-foreground shadow-md">
      <div className="relative">
        <Input
          ref={inputRef}
          autoFocus
          size="sm"
          aria-label="Find in the terminal"
          aria-invalid={find.invalid}
          placeholder="Find"
          className="h-7 w-60 pr-14"
          value={find.query}
          onChange={(event) => find.setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
            event.preventDefault();
            if (event.shiftKey) find.previous();
            else find.next();
          }}
        />
        <div className="absolute inset-y-0 right-0.5 flex items-center gap-0.5">
          <SearchFlags value={find.flags} onChange={find.setFlag} />
        </div>
      </div>
      <span
        role="status"
        className="min-w-20 px-1.5 text-center text-xs text-muted-foreground tabular-nums"
      >
        {find.invalid ? 'Not an expression' : find.position}
      </span>
      <IconButton
        size="icon-xs"
        label="Previous match"
        icon={ArrowUp}
        disabled={!find.position}
        onClick={find.previous}
      />
      <IconButton
        size="icon-xs"
        label="Next match"
        icon={ArrowDown}
        disabled={!find.position}
        onClick={find.next}
      />
      <IconButton size="icon-xs" label="Close find" icon={X} onClick={props.onClose} />
    </search>
  );
}

import { ChevronDown, ChevronUp, X } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Input } from '@/components/ui/input';
import type { Find } from './useFind';

/** Finds words in the rendered text: how many there are, the next, the one before. */
export function FindBar({ find, onClose }: { find: Find; onClose: () => void }) {
  const field = useRef<HTMLInputElement>(null);
  const asked = find.open?.asked;
  // biome-ignore lint/correctness/useExhaustiveDependencies: asked for again, it takes the keyboard again.
  useEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, [asked]);
  const none = !find.count;
  return (
    <search className="flex shrink-0 items-center gap-1 border-b px-3 py-1.5">
      <Input
        ref={field}
        aria-label="Find in the text"
        placeholder="Find"
        value={find.query}
        onChange={(event) => find.look(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Enter') find.step(event.shiftKey ? -1 : 1);
          else if (event.key === 'Escape') onClose();
          else return;
          event.preventDefault();
          event.stopPropagation();
        }}
        className="h-7 max-w-64 text-xs"
      />
      <span role="status" className="min-w-16 px-1 text-muted-foreground text-xs tabular-nums">
        {find.query && (none ? 'No match' : `${find.place} of ${find.count}`)}
      </span>
      <IconButton
        label="Previous match"
        icon={ChevronUp}
        disabled={none}
        onClick={() => find.step(-1)}
      />
      <IconButton
        label="Next match"
        icon={ChevronDown}
        disabled={none}
        onClick={() => find.step(1)}
      />
      <IconButton label="Close find" icon={X} className="ml-auto" onClick={onClose} />
    </search>
  );
}

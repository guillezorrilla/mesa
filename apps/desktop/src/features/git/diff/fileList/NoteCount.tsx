import { MessageSquare } from 'lucide-react';

/** How many comments are on a file, or in a closed folder. */
export function NoteCount({ count }: { count: number }) {
  return (
    <span className="inline-flex shrink-0 items-center gap-1 text-muted-foreground text-xs tabular-nums">
      <MessageSquare aria-label="Comments" role="img" className="size-3.5" />
      {count}
    </span>
  );
}

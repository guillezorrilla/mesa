import { Info } from 'lucide-react';
import { Button } from '@/components/ui/button';

/** In place of the + on an old line of the changes since my review: says why it has none. */
export function OldLineAsk(props: { line: number | undefined; onAsk: () => void }) {
  return (
    <span className="absolute inset-y-0 left-0 flex items-center">
      <button
        type="button"
        aria-label={`Why no comment on line ${props.line} (old)`}
        title="A comment on an old line needs All changes"
        className="ml-0.5 grid size-4 place-items-center rounded-sm bg-muted text-foreground opacity-0 group-hover/line:opacity-100 focus-visible:opacity-100"
        onClick={props.onAsk}
      >
        <Info aria-hidden className="size-3" />
      </button>
    </span>
  );
}

/** Under that line, once asked: where it can be commented on, with the way there. */
export function OldLineNote(props: { onAll: () => void }) {
  return (
    <div
      role="status"
      className="my-1.5 flex max-w-3xl flex-wrap items-center gap-x-3 gap-y-2 rounded-md border bg-background p-2.5 font-sans text-sm"
    >
      <p className="min-w-0 flex-1">
        Here the old lines are the ones you reviewed. A comment on an old line needs All changes.
      </p>
      <Button size="xs" variant="outline" onClick={props.onAll}>
        Show all changes
      </Button>
    </div>
  );
}

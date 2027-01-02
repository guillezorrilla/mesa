import { ChevronDown, ChevronRight } from 'lucide-react';

/** The arrow in the corner of a bot's or a group's row, which unfolds what is under it. */
export function RowFold(props: { name: string; unfolded: boolean; onToggle: () => void }) {
  const Chevron = props.unfolded ? ChevronDown : ChevronRight;
  return (
    <button
      type="button"
      aria-label={`${props.unfolded ? 'Fold' : 'Unfold'} ${props.name}`}
      aria-expanded={props.unfolded}
      className="absolute right-1 bottom-1 rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
      onClick={props.onToggle}
    >
      <Chevron aria-hidden className="size-3.5" />
    </button>
  );
}

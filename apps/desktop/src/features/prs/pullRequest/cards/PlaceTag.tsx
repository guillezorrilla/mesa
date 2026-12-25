import { lineLabel } from '@/features/git/diff/notes/lineLabel';
import { type Place, shortPlace } from '../threads/threadPlace';

/** Where a card is: its lines, or with `placed` the file too, as nothing around it says so. */
export function PlaceTag({ place, placed }: { place: Place; placed?: boolean }) {
  const { from, line, side } = place;
  if (placed || line === null)
    return (
      <span className="min-w-0 truncate font-mono text-muted-foreground text-xs">
        {shortPlace(place)}
      </span>
    );
  return (
    <span className="shrink-0 text-muted-foreground">
      {lineLabel(from ?? line, line, side ?? 'new')}
    </span>
  );
}

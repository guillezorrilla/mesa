import { type Place, shortPlace } from './threadPlace';

/** Where a card is, for one that nothing around it says so of. */
export const PlaceTag = ({ place }: { place: Place }) => (
  <span className="min-w-0 truncate font-mono text-muted-foreground text-xs">
    {shortPlace(place)}
  </span>
);

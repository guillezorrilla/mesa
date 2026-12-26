import type { ProviderId, TrackerTickets } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { TRACKERS } from '@/features/tickets/tracker/trackers';

/** Under the list, Load more for each tracker that has more tickets than are listed. */
export function MoreTickets(props: {
  trackers: readonly TrackerTickets[];
  reading: readonly ProviderId[];
  onMore: (entry: TrackerTickets) => void;
}) {
  const cut = props.trackers.filter((entry) => entry.more && entry.next && !entry.error);
  if (!cut.length) return null;
  return (
    <div className="flex flex-wrap gap-2 px-5 py-3">
      {cut.map((entry) => {
        const { short, nouns } = TRACKERS[entry.tracker];
        const reading = props.reading.includes(entry.tracker);
        return (
          <Button
            key={entry.tracker}
            variant="outline"
            size="sm"
            disabled={reading}
            onClick={() => props.onMore(entry)}
          >
            {reading ? `Reading ${short}...` : `Load more ${short} ${nouns}`}
          </Button>
        );
      })}
    </div>
  );
}

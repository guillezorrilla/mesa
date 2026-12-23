import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { TourNote } from './TourNote';
import { useBotsTourContext } from './useBotsTour';

/** The way back to New bot, over the screen where the person connects what their first bot needs. */
export function TourReturn() {
  const tour = useBotsTourContext();
  if (!tour?.away) return null;
  return (
    <TourNote
      step="make"
      title="Connect it here, then carry on"
      onEnd={tour.end}
      className="fixed right-6 bottom-14 z-40 w-80 bg-popover shadow-lg"
      actions={
        <Button size="sm" onClick={tour.back}>
          Back to my bot
        </Button>
      }
    >
      <Muted>Your bot waits. You can also go back and connect this later.</Muted>
    </TourNote>
  );
}

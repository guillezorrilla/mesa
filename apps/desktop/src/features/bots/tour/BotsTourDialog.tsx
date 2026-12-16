import { CalendarClock, Clock, GitPullRequest, Hash, MessagesSquare, Zap } from 'lucide-react';
import type { ReactNode } from 'react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import { useBotsTourContext } from './useBotsTour';

const CAN = [
  [Hash, 'Ask it from Slack', 'Mention it in a channel and it answers in the thread.'],
  [CalendarClock, 'Give it a routine', 'It wakes on a schedule, or when a check fails.'],
  [GitPullRequest, 'Ask it on a pull request', 'Comment there and it answers there.'],
  [MessagesSquare, 'Find it all in one chat', 'Every ask and answer, with where it came from.'],
] as const;

/** One wake of the example bot: where it came from, then what the bot said. */
function Wake({ from, children }: { from: ReactNode; children: ReactNode }) {
  return (
    <div className="space-y-1.5">
      <p className="flex items-center gap-1.5 text-muted-foreground text-xs [&_svg]:size-3.5 [&_svg]:shrink-0">
        {from}
      </p>
      <p className="rounded-lg border bg-background px-3 py-2 text-[13px] leading-snug">
        {children}
      </p>
    </div>
  );
}

/** The welcome of the bots tour: what a bot can do, beside a day of one. */
export function BotsTourDialog() {
  const tour = useBotsTourContext();
  if (!tour?.welcome) return null;
  return (
    <Dialog open onOpenChange={(open) => !open && tour.dismiss()}>
      <DialogContent
        data-testid="bots-tour-dialog"
        className="gap-0 overflow-hidden p-0 sm:max-w-3xl"
      >
        <div className="grid sm:grid-cols-[1fr_19rem]">
          <div className="flex min-w-0 flex-col gap-6 p-7">
            <DialogHeader className="gap-3 text-left">
              <Badge variant="secondary">New in Mesa 1.0</Badge>
              <DialogTitle className="text-2xl">Meet bots</DialogTitle>
              <DialogDescription>
                A bot is an agent that stays. It has a name, a goal and a memory, and works on your
                Mac even when you ask from somewhere else.
              </DialogDescription>
            </DialogHeader>
            <ul className="grid gap-4">
              {CAN.map(([Icon, title, line]) => (
                <li key={title} className="flex gap-3">
                  <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-primary" />
                  <div>
                    <p className="font-medium text-sm">{title}</p>
                    <p className="text-muted-foreground text-sm">{line}</p>
                  </div>
                </li>
              ))}
            </ul>
          </div>
          <figure
            aria-label="An example bot's chat"
            className="hidden flex-col gap-5 border-l bg-muted/40 p-6 sm:flex"
          >
            <figcaption className="flex items-center gap-2.5 pr-6">
              <BotAvatar avatar="fox-purple" size={32} />
              <span>
                <span className="block font-semibold text-sm">Scout</span>
                <span className="block text-muted-foreground text-xs">Keeps main green</span>
              </span>
            </figcaption>
            <Wake
              from={
                <>
                  <Clock aria-hidden /> Scheduled · 9:00 AM
                </>
              }
            >
              Two pull requests wait for you. Start with #42.
            </Wake>
            <Wake
              from={
                <>
                  <Hash aria-hidden /> Slack · is main green?
                </>
              }
            >
              Yes, since 10:12. The tide test was a flake.
            </Wake>
            <Wake
              from={
                <>
                  <Zap aria-hidden /> GitHub · A check failed on #42
                </>
              }
            >
              It is real: line 18 of lanterns.js.
            </Wake>
          </figure>
        </div>
        <DialogFooter className="border-t px-6 py-3">
          <Button size="sm" variant="ghost" onClick={tour.dismiss}>
            Not now
          </Button>
          <Button size="sm" onClick={tour.start}>
            {tour.existing ? `Show me with ${botLabel(tour.existing)}` : 'Make my first bot'}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

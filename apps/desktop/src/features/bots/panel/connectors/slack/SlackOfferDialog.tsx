import { Laptop, MessagesSquare, ShieldCheck, Smartphone } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { SOURCE_MARKS } from '@/features/sources/sourceMarks';
import { PlaceText } from '@/lib/place/PlaceText';
import { BotAvatar } from '../../../avatar/BotAvatar';

const PERKS = [
  [Smartphone, 'Ask from your phone', 'Mention a bot in Slack, wherever you are.'],
  [Laptop, 'The work runs on your Mac', 'With your projects and tools, in no cloud of ours.'],
  [MessagesSquare, 'The answer comes to the thread', 'Your team can read it there too.'],
  [ShieldCheck, 'Only you can ask', 'Until you add other people.'],
] as const;

/** One message of the example thread. */
function Message(props: { who: string; picture: ReactNode; children: ReactNode }) {
  return (
    <div className="flex gap-2.5">
      {props.picture}
      <div className="min-w-0 text-[13px] leading-snug">
        <p className="font-semibold">{props.who}</p>
        <p>{props.children}</p>
      </div>
    </div>
  );
}

/** Offers Slack: what asking a bot from there adds, beside a thread of one. */
export function SlackOfferDialog(props: {
  /** No bot is there yet, so one is made once Slack is connected. */
  first: boolean;
  onConnect: () => void;
  onDismiss: () => void;
}) {
  const { icon: Slack, tint } = SOURCE_MARKS.slack;
  const bot = <BotAvatar avatar="fox-purple" size={32} />;
  return (
    <Dialog open onOpenChange={(open) => !open && props.onDismiss()}>
      <DialogContent data-testid="slack-offer" className="gap-0 overflow-hidden p-0 sm:max-w-3xl">
        <div className="grid sm:grid-cols-[1fr_19rem]">
          <div className="flex min-w-0 flex-col gap-6 p-7">
            <DialogHeader className="gap-3 text-left">
              <Slack aria-hidden className={`size-7 ${tint}`} />
              <DialogTitle className="text-2xl">Ask your bots from Slack</DialogTitle>
              <DialogDescription>
                Connect it once, in six short steps, for every bot.
                {props.first && ' Then make your first bot.'}
              </DialogDescription>
            </DialogHeader>
            <ul className="grid gap-4">
              {PERKS.map(([Icon, title, line]) => (
                <li key={title} className="flex gap-3">
                  <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-primary" />
                  <div>
                    <p className="font-medium text-sm">
                      <PlaceText>{title}</PlaceText>
                    </p>
                    <p className="text-muted-foreground text-sm">{line}</p>
                  </div>
                </li>
              ))}
            </ul>
          </div>
          <figure
            aria-label="An example thread in Slack"
            className="hidden flex-col gap-5 border-l bg-muted/40 p-6 sm:flex"
          >
            <figcaption className="pr-6 font-semibold text-sm"># releases</figcaption>
            <Message
              who="You"
              picture={
                <span
                  aria-hidden
                  className="grid size-7 shrink-0 place-items-center rounded-md bg-primary/15 font-semibold text-primary text-xs"
                >
                  Y
                </span>
              }
            >
              <span className="rounded-sm bg-primary/15 px-1 text-primary">@Mesa</span> scout is
              main green?
            </Message>
            <div className="space-y-5 border-l-2 pl-3">
              <Message who="Mesa" picture={bot}>
                Scout is on it.
              </Message>
              <Message who="Mesa" picture={bot}>
                Yes, since 10:12. The tide test was a flake, so I ran it again.
              </Message>
            </div>
          </figure>
        </div>
        <DialogFooter className="border-t px-6 py-3">
          <Button size="sm" variant="ghost" onClick={props.onDismiss}>
            Not now
          </Button>
          <Button size="sm" onClick={props.onConnect}>
            Connect Slack
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

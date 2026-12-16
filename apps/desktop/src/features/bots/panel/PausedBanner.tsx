import type { BotDetail } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { CirclePause } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/useAct';
import { since } from '../botActivity';
import { usePauses } from '../pause/usePauses';
import type { Bots } from '../useBots';

/** How much the pause holds back, in words. */
function waits(waiting: BotDetail['waiting']) {
  const messages = waiting.filter(({ kind }) => kind === 'message').length;
  const runs = waiting.length - messages;
  const parts = [messages && counted(messages, 'message'), runs && counted(runs, 'run')];
  return waiting.length
    ? ` ${parts.filter(Boolean).join(' and ')} ${waiting.length === 1 ? 'waits' : 'wait'}.`
    : '';
}

/** Over the panel of a paused bot: since when, how much waits, and Resume. */
export function PausedBanner(props: {
  bots: Bots;
  name: string;
  at: string;
  waiting: BotDetail['waiting'];
  onChanged: () => Promise<void>;
}) {
  const { act, acting } = useAct();
  const { resume } = usePauses(props.bots);
  const time = new Date(props.at).toLocaleTimeString(undefined, {
    hour: 'numeric',
    minute: '2-digit',
  });
  return (
    <section
      aria-label="Paused"
      className="flex items-center gap-2.5 border-b bg-muted/60 px-4 py-2 text-sm"
    >
      <CirclePause aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <p className="min-w-0 flex-1">
        Paused since {since(props.at, Date.now())} {time}. Nothing runs.{waits(props.waiting)}
      </p>
      <Button
        size="sm"
        disabled={acting}
        onClick={() =>
          void act(async () => {
            await resume(props.name);
            await props.onChanged();
            return undefined;
          })
        }
      >
        Resume
      </Button>
    </section>
  );
}

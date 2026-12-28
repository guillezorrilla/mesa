import { relativeAgo } from '@mesa/core/browser';
import { Clock, Inbox, Smartphone, X } from 'lucide-react';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Button } from '@/components/ui/button';
import { useNow } from '@/lib/time/useNow';
import { useQueuedMessages } from './useQueuedMessages';

/** Messages a person can take back before the agent receives them. */
export function QueuedMessagesPanel(props: { sessionId: string }) {
  const now = useNow();
  const { queued, remove } = useQueuedMessages(props.sessionId);
  if (!queued.length) return null;
  const terminal = queued.some((message) => message.from === 'terminal');
  const label = terminal ? 'Queued messages' : 'Queued from your phone';
  const Icon = terminal ? Inbox : Smartphone;
  return (
    <section data-testid="queued-messages" aria-label={label} className="grid gap-1.5">
      <SectionLabel className="flex items-center gap-1.5 normal-case tracking-normal">
        <Icon aria-hidden className="size-3.5" /> {label}
      </SectionLabel>
      <ul className="grid gap-1.5">
        {queued.map((message) => (
          <li
            key={message.id}
            className="flex items-start gap-2 rounded-md border border-dashed px-2.5 py-2 text-sm"
          >
            <Clock aria-hidden className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />
            <div className="grid min-w-0 flex-1 gap-0.5">
              <p className="line-clamp-3 whitespace-pre-wrap break-words">{message.text}</p>
              <p
                className={
                  message.error ? 'text-xs text-destructive' : 'text-xs text-muted-foreground'
                }
              >
                {message.uncertain
                  ? message.error
                  : message.error
                    ? `Not sent: ${message.error}`
                    : message.from === 'terminal'
                      ? 'Waiting for an agent hook. If the session stays idle, start a turn.'
                      : `Queued ${relativeAgo(message.at, now)}, sent when this turn ends`}
              </p>
            </div>
            <Button
              variant="ghost"
              size="sm"
              aria-label={`Remove queued reply ${message.id}`}
              onClick={() => void remove(message.id)}
            >
              <X aria-hidden /> Remove
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}

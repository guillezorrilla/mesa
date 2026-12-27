import { counted } from '@mesa/core/browser';
import { Inbox, Smartphone } from 'lucide-react';
import { DropdownMenuItem, DropdownMenuSeparator } from '@/components/ui/dropdown-menu';
import { useQueuedMessages } from './useQueuedMessages';

/** First in the session's actions while replies from the phone wait: opens the box that lists them. */
export function QueuedMessagesItem(props: { sessionId: string; onSelect: () => void }) {
  const { queued } = useQueuedMessages(props.sessionId);
  if (!queued.length) return null;
  const terminal = queued.some((message) => message.from === 'terminal');
  const Icon = terminal ? Inbox : Smartphone;
  const status = terminal ? 'Waiting for an agent hook' : 'Sent when this turn ends';
  return (
    <>
      <DropdownMenuItem onSelect={props.onSelect}>
        <Icon aria-hidden className="mt-0.5 size-4 shrink-0 self-start text-muted-foreground" />
        <span>
          {counted(queued.length, 'message')} {terminal ? 'queued' : 'from your phone'}
          <span className="block text-muted-foreground text-xs">
            {queued.some((message) => message.uncertain)
              ? 'Check delivery'
              : queued.some((message) => message.error)
                ? 'Not sent'
                : status}
          </span>
        </span>
      </DropdownMenuItem>
      <DropdownMenuSeparator />
    </>
  );
}

import { counted } from '@mesa/core/browser';
import { Smartphone } from 'lucide-react';
import { DropdownMenuItem, DropdownMenuSeparator } from '@/components/ui/dropdown-menu';
import { useQueuedMessages } from './useQueuedMessages';

/** First in the session's actions while replies from the phone wait: opens the box that lists them. */
export function QueuedMessagesItem(props: { sessionId: string; onSelect: () => void }) {
  const { queued } = useQueuedMessages(props.sessionId);
  if (!queued.length) return null;
  return (
    <>
      <DropdownMenuItem onSelect={props.onSelect}>
        <Smartphone
          aria-hidden
          className="mt-0.5 size-4 shrink-0 self-start text-muted-foreground"
        />
        <span>
          {counted(queued.length, 'message')} from your phone
          <span className="block text-muted-foreground text-xs">
            {queued.some((message) => message.error) ? 'Not sent' : 'Sent when this turn ends'}
          </span>
        </span>
      </DropdownMenuItem>
      <DropdownMenuSeparator />
    </>
  );
}

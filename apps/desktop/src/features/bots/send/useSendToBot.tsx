import { Send } from 'lucide-react';
import { useState } from 'react';
import { DropdownMenuItem } from '@/components/ui/dropdown-menu';
import { useBotsContext } from '../useBots';
import { type Given, SendToBotDialog } from './SendToBotDialog';

/** "Send to bot..." for a menu and the dialog it opens; neither where there is no bot to send to. */
export function useSendToBot(given: Given, onSent?: () => void) {
  const bots = useBotsContext();
  const [open, setOpen] = useState(false);
  if (!bots?.bots?.length || bots.off) return undefined;
  return {
    open: () => setOpen(true),
    item: (
      <DropdownMenuItem data-testid="send-to-bot-item" onSelect={() => setOpen(true)}>
        <Send aria-hidden className="text-muted-foreground" /> Send to bot...
      </DropdownMenuItem>
    ),
    dialog: open && (
      <SendToBotDialog bots={bots} given={given} onSent={onSent} onClose={() => setOpen(false)} />
    ),
  };
}

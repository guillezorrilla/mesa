import type { BotGroup } from '@mesa/core';
import { Link, MessageCirclePlus, MessageSquare, Settings, Trash2 } from 'lucide-react';
import type { ReactNode } from 'react';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import { useChange } from '@/lib/calls/useChange';
import type { Bots } from '../useBots';
import { useCopyBotLink } from '../useCopyBotLink';

/** A group row's right-click menu. */
export function GroupContextMenu(props: { group: BotGroup; bots: Bots; children: ReactNode }) {
  const { group, bots } = props;
  const { change } = useChange(bots.refresh);
  const copyLink = useCopyBotLink();
  const { id } = group;
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{props.children}</ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem onSelect={() => bots.openView({ kind: 'bot-group', id })}>
          <MessageSquare aria-hidden /> Open chat
        </ContextMenuItem>
        <ContextMenuItem
          onSelect={async () => {
            const made = await change('bots.groupChat', { id });
            if (made) bots.openView({ kind: 'bot-group', id: made.chat });
          }}
        >
          <MessageCirclePlus aria-hidden /> New chat
        </ContextMenuItem>
        <ContextMenuItem onSelect={() => bots.openView({ kind: 'bot-group', id, settings: true })}>
          <Settings aria-hidden /> Settings
        </ContextMenuItem>
        <ContextMenuItem onSelect={() => void copyLink({ kind: 'bot-group', id })}>
          <Link aria-hidden /> Copy link
        </ContextMenuItem>
        <ContextMenuSeparator />
        <ContextMenuItem
          variant="destructive"
          onSelect={() => bots.openDialog({ kind: 'group-remove', id })}
        >
          <Trash2 aria-hidden /> Remove
        </ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}

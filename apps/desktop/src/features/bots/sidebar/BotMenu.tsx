import { MessageCirclePlus, MoreVertical, Pencil, Trash2 } from 'lucide-react';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';

/** A bot row's More actions, shown over its time while the row is hovered or focused. */
export function BotMenu({ name, bots }: { name: string; bots: Bots }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          aria-label={`More actions for ${botLabel(name)}`}
          className="pointer-events-none rounded p-0.5 text-muted-foreground opacity-0 hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring group-focus-within/bot:pointer-events-auto group-focus-within/bot:opacity-100 group-hover/bot:pointer-events-auto group-hover/bot:opacity-100 data-[state=open]:pointer-events-auto data-[state=open]:opacity-100"
        >
          <MoreVertical aria-hidden className="size-3.5" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent side="right" align="start">
        <DropdownMenuItem onSelect={() => bots.openDialog({ kind: 'chat', name })}>
          <MessageCirclePlus aria-hidden /> New chat
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => bots.openDialog({ kind: 'edit', name })}>
          <Pencil aria-hidden /> Edit bot
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          variant="destructive"
          onSelect={() => bots.openDialog({ kind: 'remove', name })}
        >
          <Trash2 aria-hidden className="text-destructive" /> Remove
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

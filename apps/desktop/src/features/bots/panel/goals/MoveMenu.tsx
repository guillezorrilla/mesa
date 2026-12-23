import type { BotGoalState } from '@mesa/core';
import { MoreHorizontal, Pencil, Trash2 } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { GoalMove } from '@/lib/client/bots/botWork';
import { MOVES } from './moves';

/** What can be done with a goal or a milestone, by where it is. */
export function MoveMenu(props: {
  label: string;
  state: BotGoalState;
  disabled?: boolean;
  onEdit?: () => void;
  onMove: (to: GoalMove) => void;
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton label={props.label} icon={MoreHorizontal} disabled={props.disabled} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {props.onEdit && (
          <DropdownMenuItem onSelect={props.onEdit}>
            <Pencil aria-hidden /> Edit
          </DropdownMenuItem>
        )}
        {MOVES[props.state].map(([to, name, Icon]) => (
          <DropdownMenuItem key={to} onSelect={() => props.onMove(to)}>
            <Icon aria-hidden /> {name}
          </DropdownMenuItem>
        ))}
        <DropdownMenuSeparator />
        <DropdownMenuItem
          className="text-destructive focus:text-destructive"
          onSelect={() => props.onMove('remove')}
        >
          <Trash2 aria-hidden className="text-destructive" /> Remove
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

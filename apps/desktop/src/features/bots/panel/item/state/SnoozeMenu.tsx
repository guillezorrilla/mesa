import { AlarmClock } from 'lucide-react';
import {
  DropdownMenuItem,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
} from '@/components/ui/dropdown-menu';

const SNOOZES = [
  [1, '1 day'],
  [3, '3 days'],
  [7, '1 week'],
  [30, '30 days'],
] as const;
type OnSnooze = (days: number) => void;

/** For how long items are put aside, as the items of a menu. */
export const SnoozeChoices = ({ onSnooze }: { onSnooze: OnSnooze }) =>
  SNOOZES.map(([days, label]) => (
    <DropdownMenuItem key={days} onSelect={() => onSnooze(days)}>
      {label}
    </DropdownMenuItem>
  ));

/** The same, under Snooze in an item's own menu. */
export const SnoozeMenu = ({ onSnooze }: { onSnooze: OnSnooze }) => (
  <DropdownMenuSub>
    <DropdownMenuSubTrigger>
      <AlarmClock aria-hidden className="size-4 text-muted-foreground" /> Snooze
    </DropdownMenuSubTrigger>
    <DropdownMenuSubContent>
      <SnoozeChoices onSnooze={onSnooze} />
    </DropdownMenuSubContent>
  </DropdownMenuSub>
);

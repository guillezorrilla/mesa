import type { BotItem } from '@mesa/core';
import {
  Circle,
  CircleAlert,
  CircleCheck,
  CircleDashed,
  CircleDot,
  CircleSlash,
  CircleX,
  type LucideIcon,
} from 'lucide-react';

type Mark = { label: string; icon: LucideIcon; ink: string };

export const MARKS: Record<BotItem['state'], Mark> = {
  pending: { label: 'Waits on another', icon: CircleDashed, ink: 'text-muted-foreground' },
  ready: { label: 'Planned', icon: Circle, ink: 'text-muted-foreground' },
  running: { label: 'In progress', icon: CircleDot, ink: 'text-state-working' },
  blocked: { label: 'Needs you', icon: CircleAlert, ink: 'text-state-waiting' },
  succeeded: { label: 'Done', icon: CircleCheck, ink: 'text-state-idle' },
  failed: { label: 'Failed', icon: CircleX, ink: 'text-state-failed' },
  cancelled: { label: 'Cancelled', icon: CircleSlash, ink: 'text-muted-foreground' },
};

/** An item's state as its mark: a word, a shape and a colour. */
export const itemMark = (item: Pick<BotItem, 'state' | 'needs'>) =>
  item.needs.length ? MARKS.blocked : MARKS[item.state];

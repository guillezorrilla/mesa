import type { BotItem } from '@mesa/core';
import { type ItemStatus, itemStatus, itemStatusLabel } from '@mesa/core/browser';
import {
  Circle,
  CircleAlert,
  CircleCheck,
  CircleDashed,
  CircleDotDashed,
  CircleSlash,
  CircleX,
  Clock,
  LoaderCircle,
  type LucideIcon,
  Search,
} from 'lucide-react';

type Mark = { label: string; icon: LucideIcon; ink: string };

const of = (status: ItemStatus, icon: LucideIcon, ink = 'text-muted-foreground'): Mark => ({
  label: itemStatusLabel(status),
  icon,
  ink,
});

export const MARKS: Record<BotItem['state'], Mark> = {
  pending: of('pending', CircleDotDashed),
  ready: of('ready', CircleDashed),
  queued: of('queued', CircleDashed),
  running: of('running', Circle, 'text-state-waiting'),
  blocked: of('blocked', CircleAlert, 'text-state-waiting'),
  succeeded: of('succeeded', CircleCheck, 'text-state-idle'),
  failed: of('failed', CircleX, 'text-state-failed'),
  cancelled: of('cancelled', CircleSlash),
};

export const FINDING: Mark = of('finding', Search);

/** Every status: with a worker at it the ring is open and turns, and what recovered is told from what was discarded. */
const ALL: Record<ItemStatus, Mark> = {
  ...MARKS,
  finding: FINDING,
  'at-work': of('at-work', LoaderCircle, `${MARKS.running.ink} motion-safe:animate-spin`),
  waiting: of('waiting', Clock),
  recovered: of('recovered', CircleCheck, 'text-state-idle'),
  fixed: of('fixed', CircleCheck, 'text-state-idle'),
  'not-valid': of('not-valid', CircleSlash),
  'wont-fix': of('wont-fix', CircleSlash),
  duplicate: of('duplicate', CircleSlash),
};

/** An item's state as its mark: a word, a shape and a colour. */
export const itemMark = (
  item: Pick<BotItem, 'state' | 'needs' | 'workers' | 'group' | 'outcome' | 'waiting'>,
): Mark => ALL[itemStatus(item)];

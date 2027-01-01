import type { BotItem, FindingOutcome } from '@mesa/core';
import {
  Circle,
  CircleAlert,
  CircleCheck,
  CircleDashed,
  CircleDotDashed,
  CircleSlash,
  CircleX,
  LoaderCircle,
  type LucideIcon,
  Search,
} from 'lucide-react';

type Mark = { label: string; icon: LucideIcon; ink: string };

export const MARKS: Record<BotItem['state'], Mark> = {
  pending: { label: 'Waits on another', icon: CircleDotDashed, ink: 'text-muted-foreground' },
  ready: { label: 'Planned', icon: CircleDashed, ink: 'text-muted-foreground' },
  queued: { label: 'Awaiting delivery', icon: CircleDashed, ink: 'text-muted-foreground' },
  running: { label: 'In progress', icon: Circle, ink: 'text-state-waiting' },
  blocked: { label: 'Needs you', icon: CircleAlert, ink: 'text-state-waiting' },
  succeeded: { label: 'Done', icon: CircleCheck, ink: 'text-state-idle' },
  failed: { label: 'Failed', icon: CircleX, ink: 'text-state-failed' },
  cancelled: { label: 'Cancelled', icon: CircleSlash, ink: 'text-muted-foreground' },
};

const FINDING: Mark = { label: 'Finding', icon: Search, ink: 'text-muted-foreground' };

/** In progress with a worker at it: the ring is open and turns. */
const AT_WORK: Mark = {
  ...MARKS.running,
  icon: LoaderCircle,
  ink: `${MARKS.running.ink} motion-safe:animate-spin`,
};

/** How a closed finding ended: what recovered is told from what was discarded. */
const ENDED: Record<FindingOutcome, Mark> = {
  recovered: { ...MARKS.succeeded, label: 'Recovered' },
  fixed: { ...MARKS.succeeded, label: 'Already fixed' },
  'not-valid': { ...MARKS.cancelled, label: 'Discarded: not valid' },
  'wont-fix': { ...MARKS.cancelled, label: "Discarded: won't fix" },
  duplicate: { ...MARKS.cancelled, label: 'Discarded: duplicate' },
};

/** An item's state as its mark: a word, a shape and a colour. */
export function itemMark(
  item: Pick<BotItem, 'state' | 'needs' | 'workers' | 'group' | 'outcome'>,
): Mark {
  if (item.needs.length) return MARKS.blocked;
  if (item.group === 'closed' && item.outcome) return ENDED[item.outcome];
  if (item.group === 'findings') return FINDING;
  const working = item.workers.some(({ state }) => state === 'working');
  return item.state === 'running' && working ? AT_WORK : MARKS[item.state];
}

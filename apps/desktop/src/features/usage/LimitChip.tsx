import type { AgentLimits } from '@mesa/core';
import { limitTone } from '@mesa/core/browser';
import { TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { HoverCard, HoverCardContent, HoverCardTrigger } from '@/components/ui/hover-card';
import { Progress } from '@/components/ui/progress';
import { toneIndicator } from '@/features/sessions/ContextBar';
import { cn } from '@/lib/utils';
import { AgentMark } from './AgentLabel';
import { LimitDetails } from './LimitDetails';
import { isStale } from './limitText';
import type { PercentShown } from './PlanLimitList';
import type { ChipStyle } from './statusBarFit';

/** The percent a chip shows: of what is used, or of what is left. */
const shownPercent = (percent: number, shown: PercentShown) =>
  Math.round(shown === 'used' ? percent : 100 - percent);

/**
 * One agent's chip in the status bar (#1315): its mark, then each window (Detailed) or its tightest
 * (Compact) as a mini bar and percent, or the percent alone (bare); the warning tint and mark from
 * 80, dimmed once stale. Hovering or focusing it shows the agent's details, and the pointer can
 * move into them; a click opens the Usage popover.
 */
export function LimitChip(props: {
  agent: AgentLimits;
  style: ChipStyle;
  shown: PercentShown;
  refreshing: boolean;
  /** The Usage popover is open: the details give way to it. */
  rosterOpen: boolean;
  onRoster: () => void;
  onRefresh: () => void;
  onUsage: () => void;
}) {
  const { agent, shown } = props;
  const [open, setOpen] = useState(false);
  const tightest = agent.tightest ?? agent.limits?.[0];
  if (!tightest) return null;
  const tone = limitTone(tightest.percent);
  const windows = props.style === 'detailed' ? (agent.limits ?? []) : [tightest];
  const words = shown === 'used' ? 'used' : 'left';
  return (
    <HoverCard
      open={open && !props.rosterOpen}
      // A hover that lands while the popover is open must not reopen the details once it closes.
      onOpenChange={(next) => setOpen(next && !props.rosterOpen)}
      openDelay={150}
      closeDelay={150}
    >
      <HoverCardTrigger asChild>
        <button
          type="button"
          data-testid={`limit-chip-${agent.agent}`}
          data-tone={tone}
          aria-label={`${agent.name} plan limit, ${shownPercent(tightest.percent, shown)} percent ${words}`}
          onClick={() => {
            setOpen(false);
            props.onRoster();
          }}
          className={cn(
            'flex h-5 shrink-0 items-center gap-1.5 rounded px-1.5 text-xs tabular-nums outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/50',
            tone !== 'normal' && 'bg-state-waiting/15 ring-1 ring-state-waiting/40',
            isStale(agent, Date.now()) && 'opacity-60',
          )}
        >
          <AgentMark agent={agent.agent} />
          {windows.map((limit) => (
            <span key={limit.label} className="flex items-center gap-1">
              {props.style === 'detailed' && (
                <span className="text-muted-foreground">{limit.window}</span>
              )}
              {props.style !== 'bare' && (
                <Progress
                  value={shown === 'used' ? limit.percent : 100 - limit.percent}
                  aria-hidden
                  className={cn('h-1 w-12', toneIndicator(limitTone(limit.percent)))}
                />
              )}
              <span>{shownPercent(limit.percent, shown)}%</span>
            </span>
          ))}
          {tone !== 'normal' && <TriangleAlert aria-hidden className="size-3 text-state-waiting" />}
        </button>
      </HoverCardTrigger>
      <HoverCardContent side="top" align="start" className="w-80 p-0">
        <LimitDetails
          agent={agent}
          shown={shown}
          refreshing={props.refreshing}
          onRefresh={props.onRefresh}
          onUsage={() => {
            setOpen(false);
            props.onUsage();
          }}
        />
      </HoverCardContent>
    </HoverCard>
  );
}

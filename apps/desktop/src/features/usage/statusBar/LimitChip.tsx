import type { AgentLimits, PlanLimitWindow } from '@mesa/core';
import { limitStatusText, limitTone } from '@mesa/core/browser';
import { TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { AgentMark } from '@/components/figures/AgentMark';
import { HoverCard, HoverCardContent, HoverCardTrigger } from '@/components/ui/hover-card';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { isStale, standingLimit, windowsShown } from '../limits/agentLimits';
import { LimitBar } from '../limits/LimitBar';
import { type PercentShown, shownPercent, shownValue, shownWord } from '../limits/percentShown';
import { CHIP_MARK } from './chipTone';
import { LimitDetails } from './LimitDetails';
import type { ChipStyle } from './statusBarFit';

/**
 * One agent's chip in the status bar (#1315): its mark, then each window (Detailed) or the one that
 * stands for it (Compact, standingLimit) as a mini bar and percent, or the percent alone (bare); a
 * coloured bar and a mark from 80, dimmed once stale; a question mark for an agent with no numbers.
 * Hovering or focusing it shows the agent's details, its status in words with no numbers, and the
 * pointer can move into them; a click opens the Usage popover.
 */
export function LimitChip(props: {
  agent: AgentLimits;
  style: ChipStyle;
  shown: PercentShown;
  refreshing: boolean;
  /** The Usage popover is open, or just gave this chip the focus back: the details give way. */
  rosterOpen: boolean;
  /** Opens the Usage popover, from `opener`: where the focus returns. */
  onRoster: (opener: HTMLElement) => void;
  onRefresh: () => void;
  onUsage: () => void;
}) {
  const now = useNow();
  const { agent, shown } = props;
  const [open, setOpen] = useState(false);
  const standing = standingLimit(agent, props.style);
  const tone = standing ? limitTone(standing.percent) : 'normal';
  const says = standing
    ? `, ${Math.round(shownValue(standing.percent, shown))} percent ${shownWord(shown)}`
    : `: ${limitStatusText(agent)}`;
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
          aria-label={`${agent.name} plan limit${says}`}
          onClick={(event) => {
            setOpen(false);
            props.onRoster(event.currentTarget);
          }}
          className={cn(
            'flex h-5 shrink-0 items-center gap-1.5 rounded px-1.5 text-xs tabular-nums outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/80',
            standing
              ? isStale({ at: standing.at ?? agent.at }, now) && 'opacity-60'
              : 'text-muted-foreground',
          )}
        >
          <AgentMark agent={agent.agent} />
          {windowsShown(agent, props.style, standing).map((limit) => (
            <ChipWindow key={limit.label} limit={limit} style={props.style} shown={shown} />
          ))}
          {!standing && <span aria-hidden>?</span>}
          {tone !== 'normal' && (
            <TriangleAlert aria-hidden className={cn('size-3', CHIP_MARK[tone])} />
          )}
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

/** One window in a chip: its name (Detailed), its mini bar (none when bare) and its percent. */
function ChipWindow(props: { limit: PlanLimitWindow; style: ChipStyle; shown: PercentShown }) {
  const { limit, style, shown } = props;
  return (
    <span className="flex items-center gap-1.5">
      {style === 'detailed' && <span className="text-muted-foreground">{limit.window}</span>}
      {style !== 'bare' && (
        <LimitBar
          percent={limit.percent}
          shown={shown}
          aria-hidden
          className="h-1 w-12 [&>[data-slot=progress-indicator]]:bg-muted-foreground"
        />
      )}
      <span className="text-muted-foreground">{shownPercent(limit.percent, shown)}</span>
    </span>
  );
}

import type { AgentLimits, PlanLimitWindow } from '@mesa/core';
import { limitStatusText, limitTone } from '@mesa/core/browser';
import { TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { HoverCard, HoverCardContent, HoverCardTrigger } from '@/components/ui/hover-card';
import { cn } from '@/lib/utils';
import { AgentMark } from './AgentLabel';
import { CHIP_MARK, CHIP_TINT } from './chipTone';
import { LimitBar } from './LimitBar';
import { LimitDetails } from './LimitDetails';
import { isStale, tightestOf } from './limitText';
import { type PercentShown, shownPercent, shownValue, shownWord } from './percentShown';
import type { ChipStyle } from './statusBarFit';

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
  const tightest = tightestOf(agent);
  if (!tightest) return <UnreadChip agent={agent} onRoster={props.onRoster} />;
  const tone = limitTone(tightest.percent);
  const windows = props.style === 'detailed' ? (agent.limits ?? []) : [tightest];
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
          aria-label={`${agent.name} plan limit, ${Math.round(shownValue(tightest.percent, shown))} percent ${shownWord(shown)}`}
          onClick={() => {
            setOpen(false);
            props.onRoster();
          }}
          className={cn(
            'flex h-5 shrink-0 items-center gap-1.5 rounded px-1.5 text-xs tabular-nums outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/50',
            CHIP_TINT[tone],
            isStale(agent, Date.now()) && 'opacity-60',
          )}
        >
          <AgentMark agent={agent.agent} />
          {windows.map((limit) => (
            <ChipWindow key={limit.label} limit={limit} style={props.style} shown={shown} />
          ))}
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

/** The chip of an agent with no numbers: a question mark, its status in words on hover. */
function UnreadChip(props: { agent: AgentLimits; onRoster: () => void }) {
  const { agent } = props;
  return (
    <button
      type="button"
      data-testid={`limit-chip-${agent.agent}`}
      aria-label={`${agent.name} plan limit: ${limitStatusText(agent)}`}
      title={limitStatusText(agent)}
      onClick={props.onRoster}
      className="flex h-5 shrink-0 items-center gap-1 rounded px-1.5 text-xs text-muted-foreground hover:bg-accent"
    >
      <AgentMark agent={agent.agent} />
      <span aria-hidden>?</span>
    </button>
  );
}

/** One window in a chip: its name (Detailed), its mini bar (none when bare) and its percent. */
function ChipWindow(props: { limit: PlanLimitWindow; style: ChipStyle; shown: PercentShown }) {
  const { limit, style, shown } = props;
  return (
    <span className="flex items-center gap-1">
      {style === 'detailed' && <span className="text-muted-foreground">{limit.window}</span>}
      {style !== 'bare' && (
        <LimitBar percent={limit.percent} shown={shown} aria-hidden className="h-1 w-12" />
      )}
      <span>{shownPercent(limit.percent, shown)}</span>
    </span>
  );
}

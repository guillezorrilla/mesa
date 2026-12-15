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

/**
 * One agent's chip in the status bar (#1315): its mark, a mini bar and the percent of its tightest
 * limit, with the warning tint and mark from 80 and dimmed once stale. Hovering, focusing or
 * clicking it shows the agent's details; the pointer can move into them.
 */
export function LimitChip(props: {
  agent: AgentLimits;
  refreshing: boolean;
  onRefresh: () => void;
  onUsage: () => void;
}) {
  const { agent } = props;
  const [open, setOpen] = useState(false);
  const tightest = agent.tightest ?? agent.limits?.[0];
  if (!tightest) return null;
  const percent = Math.round(tightest.percent);
  const tone = limitTone(tightest.percent);
  return (
    <HoverCard open={open} onOpenChange={setOpen} openDelay={150} closeDelay={150}>
      <HoverCardTrigger asChild>
        <button
          type="button"
          data-testid={`limit-chip-${agent.agent}`}
          data-tone={tone}
          aria-label={`${agent.name} plan limit, ${percent} percent used`}
          onClick={() => setOpen((last) => !last)}
          className={cn(
            'flex h-5 shrink-0 items-center gap-1.5 rounded px-1.5 text-xs tabular-nums outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/50',
            tone !== 'normal' && 'bg-state-waiting/15 ring-1 ring-state-waiting/40',
            isStale(agent, Date.now()) && 'opacity-60',
          )}
        >
          <AgentMark agent={agent.agent} />
          <Progress
            value={tightest.percent}
            aria-hidden
            className={cn('h-1 w-12', toneIndicator(tone))}
          />
          <span>{percent}%</span>
          {tone !== 'normal' && <TriangleAlert aria-hidden className="size-3 text-state-waiting" />}
        </button>
      </HoverCardTrigger>
      <HoverCardContent side="top" align="start" className="w-80 p-0">
        <LimitDetails
          agent={agent}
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

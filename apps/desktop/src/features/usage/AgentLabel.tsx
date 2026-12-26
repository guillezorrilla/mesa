import type { AgentLimits } from '@mesa/core';
import { AgentMark } from '@/components/figures/AgentMark';
import { cn } from '@/lib/utils';

/** An agent as Plan limits name it: its mark, its name and its plan, in plain text or as a badge. */
export function AgentLabel(props: { agent: AgentLimits; planBadge?: boolean }) {
  return (
    <span className="flex min-w-0 items-center gap-2">
      <AgentMark agent={props.agent.agent} />
      <span className="truncate font-medium">{props.agent.name}</span>
      {props.agent.plan && (
        <span
          className={cn(
            'text-muted-foreground capitalize',
            props.planBadge ? 'rounded border px-1.5 text-[11px]' : 'truncate',
          )}
        >
          {props.agent.plan}
        </span>
      )}
    </span>
  );
}

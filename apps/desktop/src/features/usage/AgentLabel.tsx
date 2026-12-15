import type { AgentLimits } from '@mesa/core';
import { cn } from '@/lib/utils';

const MARK: Record<string, string> = { claude: 'C', codex: 'X', antigravity: 'A' };

/** An agent's small lettered mark, as orca's provider icons sit beside a usage bar. */
export function AgentMark(props: { agent: string; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn(
        'inline-flex size-4 shrink-0 items-center justify-center rounded border bg-background font-semibold text-[9px] text-muted-foreground leading-none',
        props.className,
      )}
    >
      {MARK[props.agent] ?? props.agent.slice(0, 1).toUpperCase()}
    </span>
  );
}

/** An agent as Plan limits name it: its mark, its name and its plan. */
export function AgentLabel(props: { agent: AgentLimits; className?: string }) {
  return (
    <span className={cn('flex min-w-0 items-center gap-2', props.className)}>
      <AgentMark agent={props.agent.agent} />
      <span className="truncate font-medium">{props.agent.name}</span>
      {props.agent.plan && (
        <span className="truncate text-muted-foreground capitalize">{props.agent.plan}</span>
      )}
    </span>
  );
}

import type { AgentLimits } from '@mesa/core';
import { cn } from '@/lib/utils';
import { AGENT_LOGOS } from './agentLogos';

/** An agent's logo, as orca's provider icons sit beside a usage bar; its first letter without one. */
export function AgentMark(props: { agent: string; className?: string }) {
  const logo = AGENT_LOGOS[props.agent];
  if (logo)
    return (
      <svg
        aria-hidden
        viewBox="0 0 24 24"
        fill="currentColor"
        data-logo={props.agent}
        className={cn('size-3.5 shrink-0', logo.className, props.className)}
      >
        <path d={logo.path} />
      </svg>
    );
  return (
    <span
      aria-hidden
      className={cn(
        'inline-flex size-4 shrink-0 items-center justify-center rounded border bg-background font-semibold text-[9px] text-muted-foreground leading-none',
        props.className,
      )}
    >
      {props.agent.slice(0, 1).toUpperCase()}
    </span>
  );
}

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

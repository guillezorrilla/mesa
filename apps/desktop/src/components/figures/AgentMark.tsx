import { AGENT_LOGO_PATHS } from '@mesa/core/browser';
import { cn } from '@/lib/utils';
import { AGENT_LOGO_COLORS } from './agentLogos';

/** An agent's logo, as orca's provider icons sit beside a usage bar; its first letter without one. */
export function AgentMark(props: { agent: string; className?: string }) {
  const logo = AGENT_LOGO_PATHS[props.agent];
  if (logo)
    return (
      <svg
        aria-hidden
        viewBox="0 0 24 24"
        fill="currentColor"
        data-logo={props.agent}
        className={cn('size-3.5 shrink-0', AGENT_LOGO_COLORS[props.agent], props.className)}
      >
        <path d={logo} />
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

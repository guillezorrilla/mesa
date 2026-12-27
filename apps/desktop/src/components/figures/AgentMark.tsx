import { cn } from '@/lib/utils';
import { AGENT_LOGOS } from './agentLogos';

/** An agent's logo, as orca's provider icons sit beside a usage bar; its first letter without one. */
export function AgentMark(props: { agent: string; className?: string; title?: string }) {
  const logo = AGENT_LOGOS[props.agent];
  const sized = props.title
    ? 'size-full'
    : cn('size-3.5 shrink-0', logo?.className, props.className);
  const mark = logo ? (
    <svg
      aria-hidden
      viewBox="0 0 24 24"
      fill="currentColor"
      data-logo={props.agent}
      className={sized}
    >
      <path d={logo.path} />
    </svg>
  ) : (
    <span
      aria-hidden
      className={cn(
        'inline-flex items-center justify-center rounded border bg-background font-semibold text-[9px] text-muted-foreground leading-none',
        props.title ? 'size-full' : cn('size-4 shrink-0', props.className),
      )}
    >
      {props.agent.slice(0, 1).toUpperCase()}
    </span>
  );
  if (!props.title) return mark;
  return (
    <span
      role="img"
      aria-label={props.title}
      title={props.title}
      className={cn(
        'inline-flex shrink-0 items-center justify-center',
        logo ? cn('size-3.5', logo.className) : 'size-4',
        props.className,
      )}
    >
      {mark}
    </span>
  );
}

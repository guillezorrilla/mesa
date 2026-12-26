import { agentLabel } from '@mesa/core/browser';
import { AgentMark } from '@/components/figures/AgentMark';
import { cn } from '@/lib/utils';

/**
 * A session's coding agent as one subtle icon (Claude, Codex, Antigravity), named for screen
 * readers and on hover unless `decorative` (when its name sits beside it); nothing for a plain
 * terminal or an absent agent.
 */
export function SessionAgentIcon(props: {
  agent?: string;
  /** Omit the tooltip and accessible name when the agent's name is already shown beside it. */
  decorative?: boolean;
  className?: string;
}) {
  if (!props.agent || props.agent === 'terminal') return null;
  return (
    <AgentMark
      agent={props.agent}
      title={props.decorative ? undefined : agentLabel(props.agent)}
      className={cn('size-3 opacity-80', props.className)}
    />
  );
}

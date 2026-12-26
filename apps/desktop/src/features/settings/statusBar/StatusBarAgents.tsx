import type { Config } from '@mesa/core';
import { AGENT_LABELS, AGENT_NAMES } from '@mesa/core/browser';
import { Check } from 'lucide-react';
import { cn } from '@/lib/utils';

type Hidden = Config['appearance']['statusBarHidden'];

/** A chip per agent, pressed while the status bar shows it; a click hides it or shows it again. */
export function StatusBarAgents(props: {
  hidden: Hidden;
  disabled: boolean;
  onHidden: (hidden: Hidden) => void;
}) {
  const { hidden } = props;
  return (
    <span className="flex flex-wrap gap-2">
      {AGENT_NAMES.map((agent) => {
        const shown = !hidden.includes(agent);
        return (
          <button
            key={agent}
            type="button"
            aria-pressed={shown}
            disabled={props.disabled}
            onClick={() =>
              props.onHidden(shown ? [...hidden, agent] : hidden.filter((name) => name !== agent))
            }
            className={cn(
              'flex items-center gap-1 rounded-full border px-3 py-1 text-xs',
              shown ? 'bg-picked text-foreground' : 'text-muted-foreground',
            )}
          >
            {shown && <Check aria-hidden className="size-3" />}
            {AGENT_LABELS[agent]}
          </button>
        );
      })}
    </span>
  );
}

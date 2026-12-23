import { AGENT_LABELS, type Agent, defaultName, offeredName } from '@mesa/core/browser';
import { Bot, ChevronDownIcon } from 'lucide-react';
import { useRef, useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { AgentMark } from '@/features/usage/AgentLabel';
import { useOptional } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { ModelList } from './ModelList';
import { modelAgents } from './modelAgents';

/** The agent and the model something runs with; an empty agent or model is the default one. */
export type RunsWith = { agent: '' | Agent; model: string };

const agentOption = (agent: Agent) =>
  [
    agent,
    <span key={agent} className="flex items-center justify-center gap-1.5">
      <AgentMark agent={agent} />
      {AGENT_LABELS[agent].replace(' CLI', '')}
    </span>,
  ] as const;

/**
 * Picks a model from those its agent offers now (`mesa agents models`), the same way for each
 * agent: one line per family, with what it is for and its context size. With `agents`, the agent
 * is picked first, at the top of the same menu.
 */
export function ModelField(props: {
  label: string;
  id?: string;
  agents?: boolean;
  /** With `agents`: the agent an empty one stands for, when it is known. */
  defaultAgent?: Agent | undefined;
  value: RunsWith;
  onChange: (value: RunsWith) => void;
}) {
  const { agent, model } = props.value;
  const [open, setOpen] = useState(false);
  const list = useRef<HTMLDivElement>(null);
  const { data, busy } = useOptional('agents.models');
  const offered = agent ? data?.[agent] : undefined;
  const byDefault = props.defaultAgent;
  const name = agent
    ? model
      ? offeredName(offered, model)
      : defaultName(offered)
    : defaultName(byDefault && data?.[byDefault]);
  return (
    // Modal, so its list scrolls with the wheel inside the dialog that holds it.
    <Popover modal open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          id={props.id}
          type="button"
          variant="outline"
          // The name it shows is part of what a screen reader says.
          aria-label={`${props.label}: ${name}`}
          title={name}
          className="w-full min-w-0 justify-start px-3 font-normal"
        >
          {props.agents &&
            (agent ? (
              <AgentMark agent={agent} className="size-4" />
            ) : (
              <Bot aria-hidden className="text-muted-foreground" />
            ))}
          <span className="min-w-0 flex-1 truncate text-left">{name}</span>
          <ChevronDownIcon aria-hidden className="text-muted-foreground opacity-50" />
        </Button>
      </PopoverTrigger>
      <PopoverContent
        // Above and as tall for each agent, so the agents stay put while one is picked.
        side={props.agents ? 'top' : 'bottom'}
        align={props.agents ? 'end' : 'start'}
        aria-label={props.label}
        className={cn('w-88 rounded-xl p-1.5', props.agents && 'min-h-82 w-96')}
        onOpenAutoFocus={(event) => {
          if (!list.current) return;
          event.preventDefault();
          list.current.focus();
        }}
      >
        {props.agents && (
          <SegmentedControl
            wide
            label="Agent"
            options={[['', 'Default'], ...modelAgents(data, agent).map(agentOption)]}
            value={agent}
            onChange={(next) => props.onChange({ agent: next, model: '' })}
          />
        )}
        {agent ? (
          <ModelList
            key={agent}
            ref={list}
            agent={agent}
            offered={offered}
            busy={busy}
            model={model}
            className={props.agents ? 'mt-1.5' : undefined}
            onPick={(picked) => {
              props.onChange({ agent, model: picked });
              setOpen(false);
            }}
          />
        ) : (
          <Muted size="xs" className="px-2.5 py-3">
            {byDefault
              ? `Runs with ${AGENT_LABELS[byDefault]}, your default agent, on the model it is set to.`
              : 'Mesa picks the agent and the model.'}
          </Muted>
        )}
      </PopoverContent>
    </Popover>
  );
}

import type { AgentModels } from '@mesa/core';
import {
  AGENT_LABELS,
  type Agent,
  contextSize,
  defaultName,
  offeredModel,
  offeredName,
} from '@mesa/core/browser';
import { Check } from 'lucide-react';
import type { Ref } from 'react';
import { Muted } from '@/components/text/Muted';
import { Command, CommandGroup, CommandItem, CommandList } from '@/components/ui/command';
import { cn } from '@/lib/utils';

/** cmdk's value of the first row: an empty one it would not select. */
const DEFAULT = 'default';

/** An agent's models, a line each, after the line that follows what the agent is set to. */
export function ModelList(props: {
  ref: Ref<HTMLDivElement>;
  agent: Agent;
  offered: AgentModels | undefined;
  /** The list is being read. */
  busy: boolean;
  /** The model picked; empty is the default. */
  model: string;
  className?: string;
  onPick: (model: string) => void;
}) {
  const { offered, model } = props;
  const label = AGENT_LABELS[props.agent];
  const models = offered?.models ?? [];
  const current = offeredModel(offered, model)?.id ?? model;
  const rows = [
    {
      id: '',
      name: defaultName(offered),
      hint: `The model ${label} is set to`,
      context: undefined,
    },
    ...models,
    // One picked before that the agent no longer lists stays, so the list shows what is set.
    ...(model && !models.some(({ id }) => id === current)
      ? [
          {
            id: model,
            name: offeredName(offered, model),
            hint: 'Picked before',
            context: undefined,
          },
        ]
      : []),
  ];
  return (
    <Command
      ref={props.ref}
      label={`${label} models`}
      shouldFilter={false}
      defaultValue={current || DEFAULT}
      className={cn('h-auto outline-none', props.className)}
    >
      <CommandList className="max-h-[min(24rem,var(--radix-popover-content-available-height))]">
        <CommandGroup className="p-0">
          {rows.map(({ id, name, hint, context }) => (
            <CommandItem
              key={id}
              value={id || DEFAULT}
              aria-checked={id === current}
              className="items-start gap-3 rounded-lg px-2.5 py-2"
              onSelect={() => props.onPick(id)}
            >
              <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span>{name}</span>
                {hint && (
                  <span title={hint} className="truncate text-muted-foreground text-xs">
                    {hint}
                  </span>
                )}
              </span>
              {context && (
                <span
                  title={`${contextSize(context)} tokens of context`}
                  className="mt-0.5 text-muted-foreground text-xs tabular-nums"
                >
                  {contextSize(context)}
                </span>
              )}
              <Check
                aria-hidden
                className={cn('mt-0.5 text-primary', id !== current && 'invisible')}
              />
            </CommandItem>
          ))}
        </CommandGroup>
      </CommandList>
      {!models.length && (
        <Muted size="xs" className="px-2.5 py-2">
          {props.busy ? `Reading ${label}'s models...` : `${label} did not list its models.`}
        </Muted>
      )}
    </Command>
  );
}

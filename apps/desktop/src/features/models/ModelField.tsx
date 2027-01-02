import { AGENT_LABELS, type Agent } from '@mesa/core/browser';
import { Bot } from 'lucide-react';
import { PickerField, type PickerRow } from '@/components/controls/PickerField';
import { AgentMark } from '@/components/figures/AgentMark';
import { useOptional } from '@/lib/calls/useCommand';
import { rememberPick, useRecentPicks } from '@/lib/recentPicks';
import { modelAgents } from './modelAgents';
import { modelItems, modelValue, type RunsWith, runsWithOf, UNSET } from './modelItems';

/**
 * Picks a model from those its agent offers now (`mesa agents models`), grouped by agent. With
 * `agents` it lists those of every agent there is, else only the models of `value`'s agent. An
 * empty model shows as the one the agent is set to; a pick always names its model, so what runs is
 * what the row said.
 */
export function ModelField({
  label,
  agents,
  defaultAgent,
  unset,
  follow,
  value,
  onChange,
  ...row
}: PickerRow & {
  label: string;
  agents?: boolean;
  /** With `agents`: the agent an empty one stands for, when it is known. */
  defaultAgent?: Agent | undefined;
  /** What no agent means where Mesa picks it, which is then a choice of its own. */
  unset?: string | undefined;
  /** An empty model follows the agent's setting, also when it changes: a choice of its own. */
  follow?: boolean;
  value: RunsWith;
  onChange: (value: RunsWith) => void;
}) {
  const { data, busy } = useOptional('agents.models');
  const agent = value.agent || defaultAgent;
  const itemsOf = (each: Agent) =>
    modelItems(each, data?.[each], {
      busy,
      picked: each === agent ? value.model : '',
      isDefault: !agents || each === defaultAgent,
    });
  const offered = agents ? modelAgents(data, value.agent) : agent ? [agent] : [];
  const named = (model: string) =>
    agent && itemsOf(agent).find((item) => item.value === modelValue(agent, data?.[agent], model));
  const model = named(value.model);
  const following = follow && agent && !value.model;
  const current = !agent
    ? UNSET
    : following
      ? `${agent}:`
      : modelValue(agent, data?.[agent], value.model);
  const mesaPicks = {
    icon: <Bot aria-hidden className="size-3.5 text-muted-foreground" />,
    name: 'Default',
    detail: unset,
  };
  return (
    <PickerField
      {...row}
      label={label}
      placeholder={agents ? 'Search agents and models' : 'Search models'}
      shown={
        agent
          ? {
              icon: <AgentMark agent={agent} />,
              name: AGENT_LABELS[agent],
              detail: model ? model.name : undefined,
              // One picked by name is not followed, even when it is the default now.
              // An agent that names no default says so as its model already.
              tag: follow
                ? following && model?.tag
                  ? 'default'
                  : undefined
                : model
                  ? model.tag
                  : undefined,
            }
          : mesaPicks
      }
      value={current}
      groups={[
        ...(unset ? [{ items: [{ value: UNSET, ...mesaPicks }] }] : []),
        // An agent that names no default lists this same choice as its Default model.
        ...(follow && agent && !itemsOf(agent).some((item) => item.value === `${agent}:`)
          ? [
              {
                items: [
                  {
                    value: `${agent}:`,
                    icon: <AgentMark agent={agent} />,
                    name: "The agent's setting",
                    detail: named('')?.name,
                  },
                ],
              },
            ]
          : []),
        ...offered.map((each) => ({ heading: AGENT_LABELS[each], items: itemsOf(each) })),
      ]}
      recent={useRecentPicks('model')}
      onPick={(picked) => {
        const next = runsWithOf(picked);
        // Following a setting is no model to offer in other pickers.
        if (next.model) rememberPick('model', picked);
        onChange(next);
      }}
    />
  );
}

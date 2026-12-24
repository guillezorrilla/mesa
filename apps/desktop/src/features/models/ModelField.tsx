import { AGENT_LABELS, type Agent } from '@mesa/core/browser';
import { Bot } from 'lucide-react';
import { PickerField, type PickerRow } from '@/components/controls/PickerField';
import { AgentMark } from '@/features/usage/AgentLabel';
import { useOptional } from '@/lib/calls/useCommand';
import { recentPicks, rememberPick } from '@/lib/recentPicks';
import { BOT_AGENTS, modelAgents } from './modelAgents';
import { modelItems, modelValue } from './modelItems';

/** The agent and the model something runs with; an empty agent or model is the default one. */
export type RunsWith = { agent: '' | Agent; model: string };

/** A picker's value for no agent: Mesa picks one. */
const UNSET = ':';

/**
 * Picks a model from those its agent offers now (`mesa agents models`), grouped by agent. With
 * `agents` it lists those of a session or of a bot, else only the models of `value`'s agent. The
 * model an agent is set to is picked as the empty one, so it follows a later change.
 */
export function ModelField({
  label,
  agents,
  defaultAgent,
  unset,
  value,
  onChange,
  ...row
}: PickerRow & {
  label: string;
  agents?: 'session' | 'bot';
  /** With `agents`: the agent an empty one stands for, when it is known. */
  defaultAgent?: Agent | undefined;
  /** What no agent means where Mesa picks it, which is then a choice of its own. */
  unset?: string | undefined;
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
  const offered =
    agents === 'session'
      ? modelAgents(data, value.agent)
      : agents === 'bot'
        ? BOT_AGENTS
        : agent
          ? [agent]
          : [];
  const current = agent ? modelValue(agent, data?.[agent], value.model) : UNSET;
  const model = agent && itemsOf(agent).find((item) => item.value === current);
  const mesaPicks = {
    icon: <Bot aria-hidden className="size-3.5 text-muted-foreground" />,
    name: 'Default',
    detail: unset,
  };
  return (
    <PickerField
      {...row}
      label={label}
      search={agents ? 'Search agents and models' : 'Search models'}
      shown={
        agent
          ? {
              icon: <AgentMark agent={agent} />,
              name: AGENT_LABELS[agent],
              detail: model ? model.name : undefined,
              tag: model ? model.tag : undefined,
            }
          : mesaPicks
      }
      value={current}
      groups={[
        ...(unset ? [{ items: [{ value: UNSET, ...mesaPicks }] }] : []),
        ...offered.map((each) => ({ heading: AGENT_LABELS[each], items: itemsOf(each) })),
      ]}
      recent={recentPicks('model')}
      onPick={(picked) => {
        rememberPick('model', picked);
        const at = picked.indexOf(':');
        onChange({ agent: picked.slice(0, at) as RunsWith['agent'], model: picked.slice(at + 1) });
      }}
    />
  );
}

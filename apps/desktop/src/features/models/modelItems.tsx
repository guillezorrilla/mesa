import type { AgentModels } from '@mesa/core';
import {
  AGENT_LABELS,
  type Agent,
  contextSize,
  offeredModel,
  offeredName,
} from '@mesa/core/browser';
import type { PickerItem } from '@/components/controls/PickerList';
import { AgentMark } from '@/features/usage/AgentLabel';

/** The model an agent is set to, by the id it is listed under. */
const ownModel = (offered: AgentModels | undefined) =>
  offered?.default && (offeredModel(offered, offered.default)?.id ?? offered.default);

/** An agent and its model as a picker's value; the model it is set to is the empty one. */
export function modelValue(agent: Agent, offered: AgentModels | undefined, model: string) {
  const id = offeredModel(offered, model)?.id ?? model;
  return `${agent}:${id === ownModel(offered) ? '' : id}`;
}

/** An agent's models as a picker's rows, the one it is set to tagged when `isDefault`. */
export function modelItems(
  agent: Agent,
  offered: AgentModels | undefined,
  now: {
    /** The list is being read. */
    busy: boolean;
    /** The model picked, which stays listed when the agent no longer offers it. */
    picked: string;
    isDefault: boolean;
  },
): PickerItem[] {
  const models = offered?.models ?? [];
  const own = ownModel(offered);
  const listed = (id: string) => id === own || models.some((model) => model.id === id);
  const picked = offeredModel(offered, now.picked)?.id ?? now.picked;
  const rows = [
    ...(own && models.some(({ id }) => id === own)
      ? []
      : [
          {
            id: own ?? '',
            name: own ? offeredName(offered, own) : 'Default model',
            hint: models.length
              ? undefined
              : now.busy
                ? 'Reading its models...'
                : 'It did not list its models',
            context: undefined,
          },
        ]),
    ...models,
    ...(picked && !listed(picked)
      ? [
          {
            id: picked,
            name: offeredName(offered, picked),
            hint: 'Picked before',
            context: undefined,
          },
        ]
      : []),
  ];
  return rows.map(({ id, name, hint, context }) => ({
    value: modelValue(agent, offered, id),
    icon: <AgentMark agent={agent} />,
    name,
    detail: [hint, context && contextSize(context)].filter(Boolean).join(', ') || undefined,
    tag: own && id === own && now.isDefault ? 'default' : undefined,
    search: `${AGENT_LABELS[agent]} ${name}`,
  }));
}

import { type Agent, startEfforts } from '@mesa/core/browser';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { ModelField } from '@/features/models/ModelField';
import type { RunsWith } from '@/features/models/modelItems';

/** A model and an effort, side by side where both fit; empty is the agent's own. */
export function ModelFields(props: {
  id: string;
  /** Whose: the bot's, picked with its agent, or its workers', which run on that agent. */
  of: 'bot' | 'workers';
  agent: Agent;
  /** The user's default agent, when it is known. */
  defaultAgent?: Agent | undefined;
  model: string;
  effort: string;
  onModel: (runsWith: RunsWith) => void;
  onEffort: (effort: string) => void;
}) {
  const bot = props.of === 'bot';
  return (
    <div className="flex w-full max-w-100 flex-wrap gap-2">
      <div className="min-w-60 flex-1">
        <ModelField
          id={props.id}
          framed
          follow
          label={bot ? 'Agent and model' : 'Worker model'}
          {...(bot && { agents: true, defaultAgent: props.defaultAgent })}
          value={{ agent: props.agent, model: props.model }}
          onChange={props.onModel}
        />
      </div>
      <div className="w-36 shrink-0">
        <NativeSelect
          aria-label={bot ? 'Effort' : 'Worker effort'}
          value={props.effort}
          onChange={(event) => props.onEffort(event.target.value)}
        >
          <NativeSelectOption value="">Default effort</NativeSelectOption>
          {startEfforts(props.agent).map(({ id, label }) => (
            <NativeSelectOption key={id} value={id}>
              {label}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </div>
    </div>
  );
}

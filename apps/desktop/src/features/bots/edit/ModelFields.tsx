import { startEfforts } from '@mesa/core/browser';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { ModelField } from '@/features/models/ModelField';

/** A model and an effort of `agent`, side by side; empty is the agent's own. */
export function ModelFields(props: {
  /** Whose: "Model" or "Worker model", for a screen reader. */
  of: 'Model' | 'Worker model';
  agent: 'claude' | 'codex';
  model: string;
  effort: string;
  onModel: (model: string) => void;
  onEffort: (effort: string) => void;
}) {
  return (
    <div className="flex gap-2">
      <div className="w-56">
        <ModelField
          label={props.of}
          value={{ agent: props.agent, model: props.model }}
          onChange={({ model }) => props.onModel(model)}
        />
      </div>
      <div className="w-28">
        <NativeSelect
          aria-label={props.of === 'Model' ? 'Effort' : 'Worker effort'}
          value={props.effort}
          onChange={(event) => props.onEffort(event.target.value)}
        >
          <NativeSelectOption value="">Default</NativeSelectOption>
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

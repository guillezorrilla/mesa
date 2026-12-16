import { startChoices } from '@mesa/core/browser';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';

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
  const { models, efforts } = startChoices(props.agent);
  const listed = models.some(({ id }) => id === props.model);
  const choices =
    listed || !props.model ? models : [{ id: props.model, label: props.model }, ...models];
  return (
    <div className="flex gap-2">
      <div className="w-40">
        {models.length ? (
          <NativeSelect
            aria-label={props.of}
            value={props.model}
            onChange={(event) => props.onModel(event.target.value)}
          >
            <NativeSelectOption value="">Default model</NativeSelectOption>
            {choices.map(({ id, label }) => (
              <NativeSelectOption key={id} value={id}>
                {label}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        ) : (
          // Codex names its models only to a running session.
          <Input
            aria-label={props.of}
            value={props.model}
            placeholder="Default model"
            onChange={(event) => props.onModel(event.target.value)}
          />
        )}
      </div>
      <div className="w-28">
        <NativeSelect
          aria-label={props.of === 'Model' ? 'Effort' : 'Worker effort'}
          value={props.effort}
          onChange={(event) => props.onEffort(event.target.value)}
        >
          <NativeSelectOption value="">Default</NativeSelectOption>
          {efforts.map(({ id, label }) => (
            <NativeSelectOption key={id} value={id}>
              {label}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </div>
    </div>
  );
}

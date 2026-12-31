import type { ApiProtocol } from '@mesa/core/browser';
import { useId } from 'react';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';

type Ai = Extract<ApiProtocol, { kind: 'AI' }>;

const number = (text: string) => (text.trim() ? Number(text) : undefined);

export function AiFields({ client, update }: { client: Ai; update: (next: Ai) => void }) {
  const id = useId();
  return (
    <>
      <div className="grid gap-3 @md/fields:grid-cols-2">
        <label htmlFor={`${id}provider`} className="grid gap-1">
          API format
          <NativeSelect
            id={`${id}provider`}
            aria-label="Model API format"
            value={client.provider}
            onChange={(e) =>
              update({
                ...client,
                provider: e.target.value === 'Anthropic' ? 'Anthropic' : 'OpenAI',
              })
            }
          >
            <option value="OpenAI">OpenAI Chat Completions, or compatible</option>
            <option value="Anthropic">Anthropic Messages</option>
          </NativeSelect>
        </label>
        <label htmlFor={`${id}model`} className="grid gap-1">
          Model
          <Input
            id={`${id}model`}
            aria-label="Model"
            autoComplete="off"
            spellCheck={false}
            value={client.model}
            onChange={(e) => update({ ...client, model: e.target.value })}
          />
        </label>
        <label htmlFor={`${id}tokens`} className="grid gap-1">
          Most output tokens
          <Input
            id={`${id}tokens`}
            aria-label="Most output tokens"
            type="number"
            min={1}
            placeholder={client.provider === 'Anthropic' ? '1024' : 'Set by the model'}
            value={client.maxTokens ?? ''}
            onChange={(e) => update({ ...client, maxTokens: number(e.target.value) })}
          />
        </label>
        <label htmlFor={`${id}temperature`} className="grid gap-1">
          Temperature (0 to 2)
          <Input
            id={`${id}temperature`}
            aria-label="Temperature"
            type="number"
            min={0}
            max={2}
            step={0.1}
            placeholder="Set by the model"
            value={client.temperature ?? ''}
            onChange={(e) => update({ ...client, temperature: number(e.target.value) })}
          />
        </label>
        <label htmlFor={`${id}stream`} className="grid gap-1">
          Reply
          <NativeSelect
            id={`${id}stream`}
            aria-label="Model reply"
            value={client.stream ? 'stream' : 'whole'}
            onChange={(e) => update({ ...client, stream: e.target.value === 'stream' })}
          >
            <option value="whole">When it is complete</option>
            <option value="stream">Stream as it is written</option>
          </NativeSelect>
        </label>
      </div>
      <label htmlFor={`${id}system`} className="grid gap-1">
        System prompt (optional)
        <Textarea
          id={`${id}system`}
          aria-label="System prompt"
          value={client.system ?? ''}
          onChange={(e) => update({ ...client, system: e.target.value })}
        />
      </label>
      <p className="text-muted-foreground">
        Each send is a paid call when the provider charges. Put the key in Authorization.
      </p>
    </>
  );
}

import type { ApiProtocol } from '@mesa/core/browser';
import { useId, useState } from 'react';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';

type Mcp = Extract<ApiProtocol, { kind: 'MCP' }>;

/** Each method with the parameters it takes. */
const methods = {
  'tools/list': '',
  'tools/call': '{"name": "", "arguments": {}}',
  'resources/list': '',
  'resources/templates/list': '',
  'resources/read': '{"uri": ""}',
  'prompts/list': '',
  'prompts/get': '{"name": "", "arguments": {}}',
};

const words = (text: string) => text.split(/\s+/).filter(Boolean);

export function McpFields({
  client,
  body,
  onChange,
}: {
  client: Mcp;
  body: string;
  onChange: (client: Mcp, body: string) => void;
}) {
  const id = useId();
  const [typed, setTyped] = useState('');
  const tools = (client.tools ?? []).join(' ');
  const starters: string[] = Object.values(methods);
  return (
    <>
      <label htmlFor={`${id}method`} className="grid gap-1">
        Method
        <NativeSelect
          id={`${id}method`}
          aria-label="MCP method"
          value={client.method}
          onChange={(e) => {
            const method = e.target.value as keyof typeof methods;
            // Typed parameters stay when the method changes.
            onChange({ ...client, method }, starters.includes(body) ? methods[method] : body);
          }}
        >
          {Object.keys(methods).map((method) => (
            <option key={method}>{method}</option>
          ))}
        </NativeSelect>
      </label>
      <label htmlFor={`${id}params`} className="grid gap-1">
        Parameters (JSON)
        <Textarea
          id={`${id}params`}
          aria-label="MCP parameters"
          className="min-h-28 font-mono"
          spellCheck={false}
          placeholder="{}"
          value={body}
          onChange={(e) => onChange(client, e.target.value)}
        />
        <span className="text-muted-foreground">
          Each send opens a session, asks once and ends it. A tool call can change data.
        </span>
      </label>
      <label htmlFor={`${id}tools`} className="grid gap-1">
        Allowed tools (optional)
        <Input
          id={`${id}tools`}
          aria-label="Allowed tools"
          autoComplete="off"
          spellCheck={false}
          placeholder="All tools"
          // The spaces between names are only here, while they are typed.
          value={words(typed).join(' ') === tools ? typed : tools}
          onChange={(e) => {
            const names = words(e.target.value);
            setTyped(e.target.value);
            onChange({ ...client, tools: names.length ? names : undefined }, body);
          }}
        />
        <span className="text-muted-foreground">
          Names with a space between. Only these can be listed or called.
        </span>
      </label>
    </>
  );
}

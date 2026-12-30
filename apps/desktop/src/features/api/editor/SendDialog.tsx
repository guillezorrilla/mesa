import type { ApiPair, ApiRequest } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import { effectiveVariables, needsValue } from './variables/scope';

const placeholder = /\{\{([^{}]+)\}\}/g;

function namesIn(field: string) {
  return Array.from(field.matchAll(placeholder), (match) => match[1]?.trim());
}

export function missingNames(request: ApiRequest, variables: ApiPair[]) {
  const known = effectiveVariables(variables);
  const fields = [
    request.url,
    request.body,
    ...request.headers.filter((h) => h.enabled).flatMap((h) => [h.key, h.value]),
  ];
  const names = new Set<string>();
  for (const field of fields) {
    for (const key of namesIn(field)) {
      if (key && needsValue(known.get(key)?.row.value)) names.add(key);
    }
  }
  return [...names];
}

export function SendDialog({
  request,
  variables,
  names,
  close,
  send,
}: {
  request: ApiRequest;
  variables: ApiPair[];
  names: string[];
  close: () => void;
  send: (extra: ApiPair[]) => void;
}) {
  const [inputs, set] = useState<string[]>([]);
  const extra = names.map((key, i) => ({
    key,
    value: inputs[i] ?? '',
    description: '',
    enabled: true,
  }));
  const map = effectiveVariables([...variables, ...extra]);
  const urlNames = new Set(namesIn(request.url));
  let destination = '';
  try {
    const url = new URL(
      request.url.replace(placeholder, (_, key) => map.get(key.trim())?.row.value ?? ''),
    );
    if (['http:', 'https:'].includes(url.protocol) && !url.username && !url.password)
      destination = url.origin;
  } catch {
    /* A base URL can be one of the missing values. */
  }
  return (
    <ActionDialog
      title="Values for this send"
      testId="api-send-once"
      kept
      description="These values are used once. They are never added to the saved request."
      submit={{
        testId: 'api-send-now',
        label: 'Send request',
        disabled: !destination || extra.some((v) => needsValue(v.value)),
      }}
      onSubmit={() => {
        close();
        send(extra);
      }}
      onCancel={close}
    >
      <div className="space-y-4">
        <div className="break-all font-mono text-sm">
          {request.method} {destination || 'Enter a valid HTTP or HTTPS destination'}
        </div>
        {names.map((name, i) => (
          <label htmlFor={`api-once-${i}`} className="grid gap-1 break-all text-sm" key={name}>
            {name}
            <Input
              id={`api-once-${i}`}
              type="password"
              autoComplete="new-password"
              required
              spellCheck={false}
              value={inputs[i] ?? ''}
              onChange={(e) => {
                const next = inputs.slice();
                next[i] = e.target.value;
                set(next);
              }}
            />
            {urlNames.has(name) && (
              <span className="text-xs text-muted-foreground">
                Used in the URL. Avoid sensitive values.
              </span>
            )}
          </label>
        ))}
        {!request.settings.verifyTls && (
          <ErrorLine>TLS verification is off for this request.</ErrorLine>
        )}
      </div>
    </ActionDialog>
  );
}

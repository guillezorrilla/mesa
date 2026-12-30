import type {
  ApiAuthorization,
  ApiAuthScheme,
  ApiConnection,
  ApiCookie,
  ApiPair,
  ApiRequest,
} from '@mesa/core/browser';
import { X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { protocolScheme } from '../protocol/client';
import { isAuth, schemeLabels } from './AuthorizationPanel';
import type { Uploads } from './body/useUploads';
import { CredentialFields, initialCredentials } from './CredentialFields';
import { effectiveVariables, needsValue } from './variables/scope';

const placeholder = /\{\{([^{}]+)\}\}/g;

function namesIn(field: string) {
  return Array.from(field.matchAll(placeholder), (match) => match[1]?.trim());
}

function missingNames(request: ApiRequest, variables: ApiPair[]) {
  const known = effectiveVariables(variables);
  const fields = [
    request.url,
    request.body,
    ...(request.bodyDraft?.mode === 'form-data'
      ? (request.bodyDraft.multipart?.flatMap((row) =>
          !row.enabled ? [] : row.file ? [row.key] : [row.key, row.value],
        ) ?? [])
      : []),
    ...request.headers.filter((h) => h.enabled).flatMap((h) => [h.key, h.value]),
  ];
  const names = new Set<string>();
  for (const field of fields) {
    for (const key of namesIn(field)) {
      if (key && needsValue(known.get(key)?.row.value)) names.add(key);
    }
  }
  // An unrelated environment default must never silently become a credential.
  for (const header of request.headers.filter(isAuth)) {
    for (const key of namesIn(header.value)) if (key) names.add(key);
  }
  return [...names];
}

export function sendDetails(
  request: ApiRequest,
  variables: ApiPair[],
  authorization?: ApiAuthorization,
) {
  const inherited = Object.entries(authorization ?? {})
    .filter(
      ([folder]) => !folder || request.folder === folder || request.folder.startsWith(`${folder}/`),
    )
    .sort(([a], [b]) => b.length - a.length)[0];

  const rule = request.auth === 'inherit' ? inherited?.[1] : request.auth;
  const scheme =
    typeof rule === 'string' && rule !== 'blocked' && rule !== 'none' ? rule : undefined;
  const effective =
    typeof rule === 'object' ? { ...request, headers: [...request.headers, rule] } : request;
  return { inherited, scheme, names: missingNames(effective, variables) };
}

export function SendDialog({
  request,
  variables,
  names,
  scheme,
  picks = [],
  close,
  send,
}: {
  request: ApiRequest;
  variables: ApiPair[];
  names: string[];
  scheme?: ApiAuthScheme;
  picks?: Uploads['picks'];
  close: () => void;
  send: (extra: ApiPair[], connection: ApiConnection) => void;
}) {
  const confirmOrigin = request.client && !names.length;
  const [credentials, setCredentials] = useState(() => initialCredentials(scheme));
  const [cookies, edit] = useState<ApiCookie[]>([]);
  const [material, update] = useState<Partial<ApiConnection>>({});
  const fields = (
    [
      ['proxy', 'HTTP proxy origin'],
      ['privateCa', 'Private CA file'],
      ['clientCert', 'Client certificate with key'],
    ] as const
  ).filter(([key]) => !request.client && request.settings[key]);
  const [inputs, set] = useState<Record<string, string>>({});
  const extra = names.map((key) => ({
    key,
    value: Object.hasOwn(inputs, key) ? (inputs[key] ?? '') : '',
    description: '',
    enabled: true,
  }));
  const map = effectiveVariables([...variables, ...extra]);
  const urlNames = new Set(namesIn(request.url));
  const protocol = protocolScheme(request.client);
  function origin(values: Record<string, string>, omit?: string) {
    try {
      const url = new URL(
        request.url.replace(placeholder, (_, raw: string) => {
          const key = raw.trim();
          if (key === omit) return '';
          return Object.hasOwn(values, key) ? (values[key] ?? '') : (map.get(key)?.row.value ?? '');
        }),
      );
      if (
        (protocol ? url.protocol === protocol : ['http:', 'https:'].includes(url.protocol)) &&
        !url.username &&
        !url.password
      )
        return protocol === 'mqtt:' || protocol === 'kafka:'
          ? `${protocol}//${url.host}`
          : url.origin;
    } catch {
      // A base URL can be one of the missing values.
    }
    return '';
  }
  const destination = origin(inputs);
  return (
    <ActionDialog
      title={
        scheme
          ? `${schemeLabels[scheme]} for this send`
          : confirmOrigin
            ? 'Confirm destination'
            : 'Values for this send'
      }
      testId="api-send-once"
      kept
      description={
        confirmOrigin
          ? 'This request includes credentials. Confirm the destination before sending.'
          : 'These values are used once. They are never added to the saved request.'
      }
      submit={{
        testId: 'api-send-now',
        label: 'Send request',
        disabled:
          !destination ||
          (credentials &&
            Object.entries(credentials).some(
              ([key, value]) => key !== 'sessionToken' && needsValue(value),
            )) ||
          extra.some((v) => needsValue(v.value)) ||
          fields.some(([key]) => !material[key]) ||
          cookies.some((c) => !c.key || !c.path.startsWith('/')),
      }}
      onSubmit={() => {
        close();
        send(extra, { ...material, origin: destination, cookies, credentials });
      }}
      onCancel={close}
    >
      <div className="space-y-4">
        <div className="break-all font-mono text-sm">
          {request.client?.kind ?? request.method}{' '}
          {destination ||
            (protocol
              ? `Enter a ${protocol}// destination`
              : 'Enter a valid HTTP or HTTPS destination')}
        </div>
        {scheme === 'oauth2Pkce' && (
          <p className="text-sm text-muted-foreground">
            Use a loopback API and a test provider that redirects immediately without a browser.
            Both provider URLs must share one HTTP loopback IP and port. Mesa refreshes an expired
            token once and discards the grant after this send.
          </p>
        )}
        {credentials && <CredentialFields credentials={credentials} change={setCredentials} />}
        {picks.map(({ index, file }) => (
          <p className="break-all text-sm" key={index ?? 'binary'}>
            {index === undefined ? 'Binary body' : `Field ${index + 1}`} - {file.name} ({file.size}{' '}
            bytes)
          </p>
        ))}
        {names.map((name, i) => (
          <label htmlFor={`api-once-${i}`} className="grid gap-1 break-all text-sm" key={name}>
            {name}
            <Input
              id={`api-once-${i}`}
              type="password"
              autoComplete="new-password"
              required
              spellCheck={false}
              value={extra[i]?.value ?? ''}
              onChange={(e) => {
                const value = e.target.value;
                const next = { ...inputs, [name]: value };
                const target = urlNames.has(name) ? origin(next) : destination;
                if (target !== destination) {
                  setCredentials(initialCredentials(scheme));
                  edit([]);
                  update({});
                  // Keep only the inputs that form the origin itself, such as host and port.
                  for (const key of Object.keys(inputs)) {
                    if (key === name) continue;
                    if (
                      !urlNames.has(key) ||
                      (destination && origin(inputs, key) === destination) ||
                      (target && origin(next, key) === target)
                    )
                      delete next[key];
                  }
                }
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
        {fields.map(([key, label]) => (
          <label key={key} htmlFor={`connection-${key}`} className="grid gap-1 text-sm">
            {label}
            <Input
              id={`connection-${key}`}
              autoComplete="off"
              required
              spellCheck={false}
              placeholder={
                key === 'proxy' ? 'http://proxy.example:8080' : 'Absolute path on This Mac'
              }
              value={material[key] ?? ''}
              onChange={(event) => update({ ...material, [key]: event.target.value })}
            />
          </label>
        ))}
        {!request.client && request.settings.cookies && (
          <div className="space-y-2">
            <h4 className="font-medium">Cookies for this origin</h4>
            {cookies.map((row, i) => {
              const patch = (change: Partial<ApiCookie>) =>
                edit(cookies.map((c) => (c === row ? { ...c, ...change } : c)));
              return (
                // biome-ignore lint/suspicious/noArrayIndexKey: Names and paths are editable.
                <div className="flex items-center gap-2" key={i}>
                  <Input
                    aria-label="Cookie name"
                    placeholder="Name"
                    required
                    value={row.key}
                    onChange={(event) => patch({ key: event.target.value })}
                  />
                  <Input
                    aria-label="Cookie value"
                    type="password"
                    autoComplete="new-password"
                    placeholder="Value"
                    value={row.value}
                    onChange={(event) => patch({ value: event.target.value })}
                  />
                  <Input
                    aria-label="Cookie path"
                    value={row.path}
                    onChange={(event) => patch({ path: event.target.value })}
                  />
                  <IconButton
                    label="Remove cookie"
                    icon={X}
                    onClick={() => edit(cookies.filter((c) => c !== row))}
                  />
                </div>
              );
            })}
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => edit([...cookies, { key: '', value: '', path: '/', enabled: true }])}
            >
              Add cookie
            </Button>
          </div>
        )}
        {!request.client && !request.settings.verifyTls && (
          <ErrorLine>TLS verification is off for this request.</ErrorLine>
        )}
      </div>
    </ActionDialog>
  );
}

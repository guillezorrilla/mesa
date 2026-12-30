import type { ApiAuthScheme, ApiConnection, ApiPair, ApiRequest } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { Uploads } from './body/useUploads';
import { CredentialFields } from './CredentialFields';
import { schemeLabels } from './send/authorization';
import { CookieFields } from './send/CookieFields';
import { useSendValues } from './send/useSendValues';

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
  const {
    destination,
    protocol,
    urlNames,
    extra,
    setValue,
    credentials,
    setCredentials,
    cookies,
    setCookies,
    fields,
    material,
    setMaterial,
    ready,
  } = useSendValues(request, variables, names, scheme);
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
        disabled: !ready,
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
          <Label htmlFor={`api-once-${i}`} className="grid gap-1 break-all text-sm" key={name}>
            {name}
            <Input
              id={`api-once-${i}`}
              type="password"
              autoComplete="new-password"
              required
              spellCheck={false}
              value={extra[i]?.value ?? ''}
              onChange={(e) => setValue(name, e.target.value)}
            />
            {urlNames.has(name) && (
              <span className="text-xs text-muted-foreground">
                Used in the URL. Avoid sensitive values.
              </span>
            )}
          </Label>
        ))}
        {fields.map(([key, label]) => (
          <Label key={key} htmlFor={`connection-${key}`} className="grid gap-1 text-sm">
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
              onChange={(event) => setMaterial({ ...material, [key]: event.target.value })}
            />
          </Label>
        ))}
        {!request.client && request.settings.cookies && (
          <CookieFields cookies={cookies} change={setCookies} />
        )}
        {!request.client && !request.settings.verifyTls && (
          <ErrorLine>TLS verification is off for this request.</ErrorLine>
        )}
      </div>
    </ActionDialog>
  );
}

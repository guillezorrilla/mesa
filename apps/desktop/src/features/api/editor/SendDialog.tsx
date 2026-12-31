import type { ApiAuthScheme, ApiConnection, ApiPair, ApiRequest } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useCommandWhen } from '@/lib/calls/useCommand';
import { addressHint, confirmation } from '../protocol/client';
import type { Uploads } from './body/useUploads';
import { ConnectionFields } from './ConnectionFields';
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
  jar = '',
  close,
  send,
}: {
  request: ApiRequest;
  variables: ApiPair[];
  names: string[];
  scheme?: ApiAuthScheme;
  picks?: Uploads['picks'];
  /** The workspace whose kept certificates may stand in for a path. */
  jar?: string;
  close: () => void;
  send: (extra: ApiPair[], connection: ApiConnection) => void;
}) {
  const { client, settings } = request;
  const kept = useCommandWhen(
    !!jar && !client && !!(settings.privateCa || settings.clientCert),
    'api.jar',
    { workspace: jar, action: 'list' },
  );
  const {
    destination,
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
    has,
    ready,
  } = useSendValues(request, variables, names, scheme, kept.data?.certificates);
  return (
    <ActionDialog
      title={
        scheme
          ? `${schemeLabels[scheme]} for this send`
          : client && !names.length
            ? 'Confirm destination'
            : 'Values for this send'
      }
      testId="api-send-once"
      kept
      description={
        client && !names.length && !scheme
          ? confirmation(client, request.url)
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
            (client ? addressHint(client) : 'Enter a valid HTTP or HTTPS destination')}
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
        <ConnectionFields fields={fields} material={material} change={setMaterial} kept={has} />
        {!request.client && settings.cookies && (
          <CookieFields cookies={cookies} change={setCookies} />
        )}
        {!request.client && !settings.verifyTls && (
          <ErrorLine>TLS verification is off for this request.</ErrorLine>
        )}
      </div>
    </ActionDialog>
  );
}

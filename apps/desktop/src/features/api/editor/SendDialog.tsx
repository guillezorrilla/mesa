import type { ApiAuthScheme, ApiConnection, ApiPair, ApiRequest } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Label } from '@/components/ui/label';
import { useCommandWhen } from '@/lib/calls/useCommand';
import { addressHint, confirmation } from '../protocol/client';
import type { Uploads } from './body/useUploads';
import { ConnectionFields } from './ConnectionFields';
import { CredentialFields } from './CredentialFields';
import { schemeLabels } from './send/authorization';
import { CookieFields } from './send/CookieFields';
import { useSendValues } from './send/useSendValues';
import type { Typed } from './send/useTypedAuth';
import { VariableInput } from './variables/VariableInput';

export function SendDialog({
  request,
  variables,
  names,
  scheme,
  picks = [],
  jar = '',
  typed,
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
  /** What the Authorization tab holds, and where a confirmed sign-in is kept. */
  typed: Typed;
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
    inputs,
    extra,
    once,
    unknown,
    setValue,
    credentials,
    complete,
    setCredentials,
    cookies,
    setCookies,
    fields,
    material,
    setMaterial,
    has,
    ready,
  } = useSendValues(request, variables, names, scheme, kept.data?.certificates, typed);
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
          : typed.keeps
            ? 'Authorization is saved encrypted for this address. Other values are used once.'
            : 'These values are used once. They are never added to the saved request.'
      }
      submit={{
        testId: 'api-send-now',
        label: 'Send request',
        disabled: !ready,
      }}
      onSubmit={() => {
        close();
        typed.remember(destination, credentials, inputs);
        send(once, { ...material, origin: destination, cookies, credentials: complete });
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
        {scheme && credentials && (
          <CredentialFields scheme={scheme} credentials={credentials} change={setCredentials} />
        )}
        {picks.map(({ index, file }) => (
          <p className="break-all text-sm" key={index ?? 'binary'}>
            {index === undefined ? 'Binary body' : `Field ${index + 1}`} - {file.name} ({file.size}{' '}
            bytes)
          </p>
        ))}
        {names.map((name, i) => (
          <Label htmlFor={`api-once-${i}`} className="grid gap-1 break-all text-sm" key={name}>
            {name}
            <VariableInput
              id={`api-once-${i}`}
              secret
              required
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
        {unknown && <ErrorLine>A variable named here has no value.</ErrorLine>}
        {!request.client && !settings.verifyTls && (
          <ErrorLine>TLS verification is off for this request.</ErrorLine>
        )}
      </div>
    </ActionDialog>
  );
}

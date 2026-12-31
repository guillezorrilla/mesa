import type { ApiJar, ApiJarAction } from '@mesa/core/browser';
import { X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { CertificateForm } from './CertificateForm';

type Change = ApiJarAction extends infer A
  ? A extends unknown
    ? Omit<A, 'workspace'>
    : never
  : never;

/** What this workspace keeps between sends. A cookie's value never reaches the screen. */
export function JarDialog({
  workspace,
  close,
}: {
  workspace: { id: string; name: string };
  close: () => void;
}) {
  const call = useCall();
  const read = useCommand('api.jar', { workspace: workspace.id, action: 'list' });
  const { acting, act } = useAct();
  const [changed, setChanged] = useState<ApiJar>();
  const [error, setError] = useState('');
  const jar = changed ?? read.data;
  async function change(action: Change) {
    const result = await call('api.jar', { workspace: workspace.id, ...action } as ApiJarAction);
    if (result.ok) setChanged(result.data);
    setError(result.ok ? '' : result.error.message);
    return result.ok;
  }
  const send = (action: Change) =>
    void act(async () => {
      await change(action);
      return undefined;
    });
  return (
    <ActionDialog
      title="Cookies and certificates"
      size="medium"
      testId="api-jar"
      description={`Kept for ${workspace.name} on this Mac, encrypted. They are used only by requests whose settings ask for them.`}
      finished
      onCancel={close}
      submit={{ label: 'Close', testId: 'api-jar-close', disabled: false }}
    >
      {!jar ? (
        read.error ? (
          <RetryState
            message={error || read.error.message}
            hint="If trying again does not help, start over. This forgets the kept cookies and certificates of every workspace."
            onRetry={read.refresh}
            action={
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={acting}
                onClick={() => send({ action: 'clearCookies' })}
              >
                Start over
              </Button>
            }
          />
        ) : (
          <WorkingState>Reading what is kept...</WorkingState>
        )
      ) : (
        <div className="grid gap-5 text-sm">
          <ErrorLine>{error}</ErrorLine>
          <section aria-labelledby="api-jar-cookies" className="grid gap-2">
            <div className="flex items-center gap-2">
              <h3 id="api-jar-cookies" className="mr-auto font-medium">
                Cookies
              </h3>
              {jar.cookies.length > 0 && (
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={acting}
                  onClick={() => send({ action: 'clearCookies' })}
                >
                  Clear cookies
                </Button>
              )}
            </div>
            {jar.cookies.length ? (
              <ul className="divide-y rounded-md border">
                {jar.cookies.map(({ host, path, key, secure, expires }) => (
                  <li
                    key={JSON.stringify([host, path, key])}
                    className="flex items-center gap-3 px-3 py-1.5"
                  >
                    <div className="min-w-0 flex-1 [overflow-wrap:anywhere]">
                      <span className="font-mono">{key}</span>
                      <p className="text-muted-foreground text-xs">
                        {host}
                        {path}, {secure ? 'HTTPS only, ' : ''}
                        {expires === null
                          ? 'until cleared'
                          : `until ${new Date(expires).toLocaleString()}`}
                      </p>
                    </div>
                    <IconButton
                      label={`Remove cookie ${key}`}
                      icon={X}
                      disabled={acting}
                      onClick={() => send({ action: 'removeCookie', host, path, key })}
                    />
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-muted-foreground">
                None yet. Turn on Manage cookies in a request's settings to keep the ones a server
                sets.
              </p>
            )}
          </section>
          <section aria-labelledby="api-jar-certificates" className="grid gap-2">
            <h3 id="api-jar-certificates" className="font-medium">
              Certificates
            </h3>
            {jar.certificates.length > 0 && (
              <ul className="divide-y rounded-md border">
                {jar.certificates.map(({ origin, privateCa, clientCert }) => (
                  <li key={origin} className="flex items-center gap-3 px-3 py-1.5">
                    <div className="min-w-0 flex-1 [overflow-wrap:anywhere]">
                      <span className="font-mono">{origin}</span>
                      {privateCa && (
                        <p className="text-muted-foreground text-xs">CA: {privateCa}</p>
                      )}
                      {clientCert && (
                        <p className="text-muted-foreground text-xs">Client: {clientCert}</p>
                      )}
                    </div>
                    <IconButton
                      label={`Remove certificates for ${origin}`}
                      icon={X}
                      disabled={acting}
                      onClick={() => send({ action: 'setCertificates', origin })}
                    />
                  </li>
                ))}
              </ul>
            )}
            <CertificateForm
              disabled={acting}
              keep={(certificates) => change({ action: 'setCertificates', ...certificates })}
            />
          </section>
        </div>
      )}
    </ActionDialog>
  );
}

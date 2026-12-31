import type { ApiCollection } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { CallTable } from './CallTable';
import { ServerBar } from './ServerBar';
import { useLocalServer } from './useLocalServer';

/** Passes calls to one approved origin for a while, and keeps what was asked as a collection. */
export function CaptureDialog({
  add,
  close,
}: {
  add: (collection: ApiCollection) => void;
  close: () => void;
}) {
  const server = useLocalServer('capture');
  const { setup } = server;
  const [origin, setOrigin] = useState(setup?.origin ?? '');
  const [minutes, setMinutes] = useState(String(setup?.minutes ?? 10));
  const [port, setPort] = useState(setup?.port ? String(setup.port) : '');
  const [privateCa, setPrivateCa] = useState(setup?.privateCa ?? '');
  const stopped = server.state === 'stopped';
  const requests = server.events.flatMap((event) =>
    event.type === 'exchange' ? [event.request] : [],
  );
  function save() {
    if (!setup) return;
    add({
      id: crypto.randomUUID(),
      name: `Captured from ${new URL(setup.origin).host}`,
      description: '',
      variables: [],
      // The same calls can be added again later, as other requests.
      requests: requests.map((request) => ({
        ...request,
        id: crypto.randomUUID(),
        examples: request.examples?.map((item) => ({ ...item, id: crypto.randomUUID() })),
      })),
    });
    close();
  }
  return (
    <ActionDialog
      title="Capture traffic"
      size="large"
      testId="api-capture"
      description="Mesa passes calls from this Mac to the one origin you approve, and shows them here. Any other destination is refused."
      finished
      kept
      onCancel={close}
      submit={{ label: 'Close', testId: 'api-capture-close', disabled: false }}
    >
      <form
        className="grid gap-4 text-sm"
        onSubmit={(event) => {
          event.preventDefault();
          server.start({
            origin: origin.trim(),
            minutes: Number(minutes),
            port: Number(port),
            ...(privateCa.trim() && { privateCa: privateCa.trim() }),
          });
        }}
      >
        <fieldset disabled={!stopped} className="grid min-w-0 gap-3 sm:grid-cols-2">
          <Label className="grid gap-1">
            Approved origin
            <Input
              required
              spellCheck={false}
              placeholder="https://api.example"
              value={origin}
              onChange={(event) => setOrigin(event.target.value)}
            />
          </Label>
          <Label className="grid gap-1">
            Private CA file
            <Input
              spellCheck={false}
              placeholder="Only for a private certificate"
              value={privateCa}
              onChange={(event) => setPrivateCa(event.target.value)}
            />
          </Label>
          <Label className="grid gap-1">
            Stop after (minutes)
            <Input
              required
              type="number"
              min={1}
              max={60}
              value={minutes}
              onChange={(event) => setMinutes(event.target.value)}
            />
          </Label>
          <Label className="grid gap-1">
            Port
            <Input
              type="number"
              min={1}
              max={65535}
              placeholder="Any free port"
              value={port}
              onChange={(event) => setPort(event.target.value)}
            />
          </Label>
        </fieldset>
        <p className="text-muted-foreground">
          Calls reach the real API and can change its data. Credentials become variables before
          anything is shown. Check paths and bodies for other private details before saving.
        </p>
        <ServerBar server={server} start="Approve and start">
          {requests.length > 0 && (
            <Button type="button" size="sm" variant="outline" onClick={save}>
              Add {requests.length} to a new collection
            </Button>
          )}
        </ServerBar>
        {!stopped || server.events.length ? (
          <CallTable
            label="Captured calls"
            titles={['Call', 'Status', 'Note']}
            empty="No calls yet. Use the address above in place of the origin."
            rows={server.events.map((event) =>
              event.type === 'exchange'
                ? [event.request.name, event.status, '']
                : event.type === 'failed'
                  ? [event.method, 'Failed', event.reason]
                  : [event.method, 'Refused', 'Not the approved origin'],
            )}
          />
        ) : null}
      </form>
    </ActionDialog>
  );
}

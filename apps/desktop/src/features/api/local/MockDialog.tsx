import type { ApiMockCondition, ApiRequest } from '@mesa/core/browser';
import { type ReactNode, useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { CallTable } from './CallTable';
import { ServerBar } from './ServerBar';
import { useLocalServer } from './useLocalServer';

const answers = {
  example: 'Saved example',
  status: 'One status, no body',
  malformed: 'Example cut in half',
  disconnect: 'Close without an answer',
};
type Answer = keyof typeof answers;
type Draft = { port: string; delay: string; limit: string; answer: Answer; status: string };

function draftOf({ port = 0, condition: c = {} }: { port?: number; condition?: ApiMockCondition }) {
  const answer: Answer = c.disconnect
    ? 'disconnect'
    : c.malformed
      ? 'malformed'
      : c.status
        ? 'status'
        : 'example';
  return {
    port: port ? String(port) : '',
    delay: String(c.delayMs ?? 0),
    limit: c.limit === undefined ? '' : String(c.limit),
    answer,
    status: String(c.status ?? 503),
  };
}

const conditionOf = (d: Draft): ApiMockCondition => ({
  delayMs: Number(d.delay),
  ...(d.limit && { limit: Number(d.limit) }),
  ...(d.answer === 'status' && { status: Number(d.status) }),
  ...(d.answer === 'malformed' && { malformed: true }),
  ...(d.answer === 'disconnect' && { disconnect: true }),
});

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Label className="grid gap-1">
      {label}
      {children}
    </Label>
  );
}

/** Answers calls on this Mac with the workspace's saved examples, or fails them on purpose. */
export function MockDialog({ requests, close }: { requests: ApiRequest[]; close: () => void }) {
  const server = useLocalServer('mock');
  const [draft, setDraft] = useState<Draft>(() => draftOf(server.setup ?? {}));
  const edit = (part: Partial<Draft>) => setDraft({ ...draft, ...part });
  const ready = requests.filter((request) => !request.client && request.examples?.length);
  const count = ready.reduce((sum, request) => sum + (request.examples?.length ?? 0), 0);
  const running = server.state === 'running';
  const number = (key: 'port' | 'delay' | 'limit' | 'status', min: number, max: number) => ({
    type: 'number',
    min,
    max,
    value: draft[key],
    onChange: (event: { target: HTMLInputElement }) => edit({ [key]: event.target.value }),
  });
  return (
    <ActionDialog
      title="Mock server"
      size="large"
      testId="api-mock"
      description="Answer calls on this Mac with saved examples. Nothing is sent to the real API."
      finished
      kept
      onCancel={close}
      submit={{ label: 'Close', testId: 'api-mock-close', disabled: false }}
    >
      {!count && server.state === 'stopped' ? (
        <CenteredState message="Send a request, then save its response as an example." />
      ) : (
        <form
          className="grid gap-4 text-sm"
          onSubmit={(event) => {
            event.preventDefault();
            const condition = conditionOf(draft);
            if (running) server.tell({ condition });
            else if (server.state === 'stopped')
              server.start({ requests: ready, port: Number(draft.port), condition });
          }}
        >
          <div className="grid grid-cols-2 items-end gap-3 sm:grid-cols-4">
            <Field label="Answer with">
              <NativeSelect
                value={draft.answer}
                onChange={(event) => edit({ answer: event.target.value as Answer })}
              >
                {Object.entries(answers).map(([key, label]) => (
                  <option key={key} value={key}>
                    {label}
                  </option>
                ))}
              </NativeSelect>
            </Field>
            {draft.answer === 'status' && (
              <Field label="Status">
                <Input required {...number('status', 200, 599)} />
              </Field>
            )}
            <Field label="Delay (ms)">
              <Input required {...number('delay', 0, 60000)} />
            </Field>
            <Field label="Calls before 429">
              <Input placeholder="No limit" {...number('limit', 0, 4294967295)} />
            </Field>
            {!running && (
              <Field label="Port">
                <Input placeholder="Any free port" {...number('port', 1, 65535)} />
              </Field>
            )}
          </div>
          <p className="text-muted-foreground">
            {running
              ? 'It keeps the examples it started with. Restart it to use newer ones.'
              : `${count} saved ${count === 1 ? 'example' : 'examples'} in this workspace. It runs until you stop it or quit Mesa.`}
          </p>
          <ServerBar server={server} start="Start mock server" disabled={!count}>
            {running && (
              <>
                <Button type="submit" size="sm" variant="outline">
                  Apply conditions
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  onClick={() => server.tell({ reset: {} })}
                >
                  Reset call count
                </Button>
              </>
            )}
          </ServerBar>
          {server.state !== 'stopped' || server.events.length ? (
            <CallTable
              label="Mock calls"
              titles={['Call', 'Status', 'Example']}
              empty="No calls yet. Point your client at the address above."
              rows={server.events.map((call) => [
                `${call.method} ${call.path}`,
                call.status ?? 'Closed',
                call.example ?? 'No match',
              ])}
            />
          ) : null}
        </form>
      )}
    </ActionDialog>
  );
}

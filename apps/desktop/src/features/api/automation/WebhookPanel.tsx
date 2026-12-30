import type { ApiAutomation, ApiAutomationAction } from '@mesa/core/browser';
import { useState } from 'react';
import { CopyField } from '@/components/controls/CopyField';
import { Notice } from '@/components/status/Notice';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';

export function WebhookPanel({
  data,
  send,
  pending,
}: {
  data: ApiAutomation;
  send: (action: ApiAutomationAction) => void;
  pending: boolean;
}) {
  const { webhook, capture, replay } = data;
  const [keepHours, keep] = useState(24);
  return (
    <div className="grid min-w-0 gap-3">
      <p>
        Use only test traffic you control. The receiver accepts one JSON POST on this Mac within 60
        seconds. Only the boolean ok is kept, until it expires or you clear or replay it.
      </p>
      {webhook?.state === 'unavailable' && <Notice title="Cannot read the local webhook." />}
      {webhook?.state === 'listening' && (
        <>
          <p role="status">Listening until {new Date(webhook.until).toLocaleTimeString()}</p>
          <CopyField value={webhook.url} multiline />
        </>
      )}
      {webhook?.state === 'captured' && (
        <>
          <p role="status">
            Captured {new Date(webhook.at).toLocaleString()}.
            {webhook.until && ` Expires ${new Date(webhook.until).toLocaleString()}.`}
          </p>
          <code>{JSON.stringify({ ok: webhook.ok })}</code>
          <p className="text-muted-foreground">
            Replay removes this event and sends it once to a temporary POST /verify mock on
            127.0.0.1.
          </p>
          <div className="flex gap-2">
            <Button
              size="sm"
              disabled={pending}
              onClick={() => send({ action: 'replay', id: webhook.id })}
            >
              Replay once
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={pending}
              onClick={() => send({ action: 'clear', id: webhook.id })}
            >
              Clear event
            </Button>
          </div>
        </>
      )}
      {!webhook && (
        <>
          {capture && capture !== 'captured' && <p role="status">Capture {capture}.</p>}
          {replay && (
            <p role="status">
              POST /verify / {replay.status ? `HTTP ${replay.status}` : 'No response'} /{' '}
              {replay.passed ? 'Passed' : 'Failed'}
            </p>
          )}
          <Label className="grid gap-1">
            Keep the event for
            <NativeSelect
              disabled={pending}
              value={keepHours}
              onChange={(e) => keep(Number(e.target.value))}
            >
              <option value={1}>1 hour</option>
              <option value={24}>1 day</option>
              <option value={168}>7 days</option>
            </NativeSelect>
          </Label>
          <Button
            className="justify-self-start"
            size="sm"
            disabled={pending}
            onClick={() => send({ action: 'capture', runId: crypto.randomUUID(), keepHours })}
          >
            Capture one webhook
          </Button>
        </>
      )}
    </div>
  );
}

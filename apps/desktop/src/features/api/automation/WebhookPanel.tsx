import type { ApiAutomation, ApiAutomationAction } from '@mesa/core/browser';
import { CopyField } from '@/components/controls/CopyField';
import { Notice } from '@/components/status/Notice';
import { Button } from '@/components/ui/button';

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
  return (
    <div className="grid min-w-0 gap-3">
      <p>
        Use only test traffic you control. The receiver accepts one JSON POST on this Mac within 60
        seconds. Only the boolean ok is kept until you clear or replay it.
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
          <p role="status">Captured {new Date(webhook.at).toLocaleString()}</p>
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
          <Button
            className="justify-self-start"
            size="sm"
            disabled={pending}
            onClick={() => send({ action: 'capture', runId: crypto.randomUUID() })}
          >
            Capture one webhook
          </Button>
        </>
      )}
    </div>
  );
}

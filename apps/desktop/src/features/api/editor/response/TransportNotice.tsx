import { type ApiResponse, formatBytes } from '@mesa/core/browser';
import { Notice } from '@/components/status/Notice';
import { Button } from '@/components/ui/button';

export function TransportNotice({
  error,
  partial,
  onSettings,
}: {
  error: string;
  partial?: ApiResponse;
  onSettings: () => void;
}) {
  const timedOut = error.startsWith('Request timed out.');
  const tls = error.startsWith('TLS handshake or certificate verification failed.');
  return (
    <Notice
      className="mx-5 mt-2 shrink-0 border-state-failed/30 bg-state-failed/5 py-2"
      title={error}
      action={
        (timedOut || tls) && (
          <Button variant="outline" size="sm" onClick={onSettings}>
            {timedOut ? 'Review timeout' : 'Review TLS settings'}
          </Button>
        )
      }
    >
      {partial ? (
        <p>
          Partial stream (HTTP {partial.status}). Received {formatBytes(partial.bytes)} in{' '}
          {partial.elapsedMs} ms. Only complete events are shown. Checks did not run.
        </p>
      ) : tls ? (
        'Check the server name and certificate chain before sending again.'
      ) : undefined}
    </Notice>
  );
}

import { type ApiResponse, formatBytes } from '@mesa/core/browser';
import { Frames } from './BodyPreview';
import { ExchangePanel } from './ExchangePanel';
import { HeaderList } from './HeaderList';

const summary = 'cursor-pointer py-2 text-muted-foreground focus-visible:ring-2';

/** The complete records of a stream that timed out, was cancelled or lost its connection. */
export function PartialStream({ response, media }: { response: ApiResponse; media: string }) {
  return (
    <>
      <p className="py-2 text-muted-foreground">
        Partial stream / HTTP {response.status} / {formatBytes(response.bytes)} received in{' '}
        {response.elapsedMs} ms. Checks did not run.
      </p>
      <Frames body={response.body} media={media} />
      <details>
        <summary className={summary}>Headers {response.headers.length}</summary>
        <HeaderList headers={response.headers} />
      </details>
      <details>
        <summary className={summary}>Timing and settings</summary>
        <ExchangePanel tab="Timing" result={response} />
      </details>
    </>
  );
}

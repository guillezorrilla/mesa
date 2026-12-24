import { useState } from 'react';
import type { PreviewPage } from '@/lib/bridge/platform';
import { PreviewPanel } from './preview/PreviewPanel';
import { WebPanel } from './WebPanel';

/** What the panel was opened on: a web address, or an HTML file of the session's folder. */
export type BrowserTarget = { url: string } | { preview: PreviewPage };

/** The session's browser: a web page, or the preview of a file, one at a time in its native view. */
export function BrowserPanel(props: {
  sessionId: string;
  target?: BrowserTarget;
  covered?: boolean;
}) {
  const { sessionId, target, covered } = props;
  const [closed, setClosed] = useState<BrowserTarget>();
  const shown = target === closed ? undefined : target;
  if (shown && 'preview' in shown) {
    const { checkout, path } = shown.preview;
    return (
      <PreviewPanel
        key={`${checkout ?? ''}:${path}`}
        sessionId={sessionId}
        page={shown.preview}
        covered={covered}
        onClose={() => setClosed(shown)}
      />
    );
  }
  return <WebPanel sessionId={sessionId} initialUrl={shown} covered={covered} />;
}

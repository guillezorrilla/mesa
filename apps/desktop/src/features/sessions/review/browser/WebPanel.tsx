import { useState } from 'react';
import { PanelBody } from '../../pane/PanelBody';
import { BrowserAnnotation } from './BrowserAnnotation';
import { BrowserPageBar } from './BrowserPageBar';
import { BrowserToolbar } from './BrowserToolbar';
import { useBrowserPage } from './useBrowserPage';
import { useBrowserSelection } from './useBrowserSelection';
import { useWebReview } from './useWebReview';

/** A web page in a native child WKWebView alongside one selected session's terminal. */
export function WebPanel({
  sessionId,
  initialUrl,
  covered,
}: {
  sessionId: string;
  initialUrl?: { url: string };
  /** A menu is open over the panel: the native view, which sits over the window, hides for it. */
  covered?: boolean;
}) {
  const review = useWebReview(sessionId);
  const [error, setError] = useState('');
  const selection = useBrowserSelection(sessionId, setError);
  const page = useBrowserPage({
    sessionId,
    initialUrl,
    covered,
    clearSelection: selection.clearSelection,
    setError,
  });

  return (
    <PanelBody label="Session browser">
      <BrowserToolbar
        address={page.address}
        current={page.current}
        busy={page.busy}
        acting={review.acting}
        onAddress={page.setAddress}
        onNavigate={() => void page.navigate(page.address)}
        onBack={page.back}
        onForward={page.forward}
        onReload={page.reload}
        onOpenExternal={() => review.openExternal(page.current)}
      />
      {error && (
        <p role="alert" className="p-2 text-xs text-destructive">
          {error}
        </p>
      )}
      {page.current && (
        <BrowserPageBar
          current={page.current}
          picking={selection.picking}
          onInspect={selection.inspect}
          onPick={selection.startPicking}
          onUseSelection={() => selection.takePicked(review.profile)}
        />
      )}
      {selection.probe && (
        <p className="border-b p-2 text-xs">
          {selection.probe.title}: {selection.probe.heading}
        </p>
      )}
      <section
        ref={page.surface}
        className="min-h-0 flex-1 bg-background"
        aria-label="Browser page"
      />
      <BrowserAnnotation
        sessionId={sessionId}
        profile={review.profile}
        selection={selection}
        reviews={review.reviews}
        act={review.act}
        acting={review.acting}
        onSent={review.refresh}
      />
    </PanelBody>
  );
}

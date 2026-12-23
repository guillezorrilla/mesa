import { memo, useState } from 'react';
import { said } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import { PanelBody } from '../../pane/PanelBody';
import { BrowserAnnotation } from './BrowserAnnotation';
import { BrowserPageBar } from './BrowserPageBar';
import { BrowserToolbar } from './BrowserToolbar';
import { useBrowserPage } from './useBrowserPage';
import { useBrowserSelection } from './useBrowserSelection';

/** A native child WKWebView alongside one selected session's terminal. */
export const BrowserPanel = memo(function BrowserPanel({
  sessionId,
  initialUrl,
  covered,
}: {
  sessionId: string;
  initialUrl?: { url: string };
  /** A menu is open over the panel: the native view, which sits over the window, hides for it. */
  covered?: boolean;
}) {
  const call = useCall();
  const { act, acting } = useAct();
  const profile = useCommand('profile.get');
  const responses = useCommand('review.responses', { id: sessionId });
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
        acting={acting}
        onAddress={page.setAddress}
        onNavigate={() => void page.navigate(page.address)}
        onBack={page.back}
        onForward={page.forward}
        onReload={page.reload}
        onOpenExternal={() =>
          void act(async () => {
            const result = await call('browser.external', { url: page.current });
            return result.ok
              ? said('Opened in default browser')
              : { text: result.error.message, tone: 'alert' };
          })
        }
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
          onUseSelection={() => selection.takePicked(profile.data?.profile)}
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
        profile={profile.data?.profile}
        selection={selection}
        reviews={responses.data?.reviews}
        act={act}
        acting={acting}
        onSent={() => void responses.refresh()}
      />
    </PanelBody>
  );
});

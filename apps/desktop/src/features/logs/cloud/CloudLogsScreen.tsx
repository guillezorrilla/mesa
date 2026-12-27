import { ALL_ENVS, plainTitle } from '@mesa/core/browser';
import { ArrowLeft, BookmarkPlus } from 'lucide-react';
import { useEffect, useEffectEvent, useState } from 'react';
import { KeptScreen } from '@/components/layout/KeptScreen';
import { CenteredState } from '@/components/status/CenteredState';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import type { CloudFilters } from '@/lib/client/projects/logs';
import type { CloudMode } from '@/lib/window/workspaceView';
import { CloudFilterBar } from './CloudFilterBar';
import { projectsLabel } from './entries/cloudLines';
import { CloudErrorsPanel } from './errors/CloudErrorsPanel';
import { CloudExplorerPanel } from './explorer/CloudExplorerPanel';
import { restoredFilters } from './restoredFilters';
import { CloudSetupPanel } from './setup/CloudSetupPanel';
import type { CloudLogsView } from './types';
import { useCloudLogsConfig } from './useCloudLogsConfig';
import { CloudQueryLibrary } from './views/CloudQueryLibrary';
import { SaveViewDialog } from './views/SaveViewDialog';
import { useRecentQueries } from './views/useRecentQueries';

/**
 * Logs' main area (CONTEXT.md, Cloud Logs): the setup until logs.gcp is set, then
 * the bar over two views: Errors (incidents, master and detail) and the Explorer with Claude beside
 * it. The filters live in the view, so a saved view, an error or an Ask opens them.
 */
export function CloudLogsScreen(props: {
  mode: CloudMode;
  filters: CloudFilters;
  ask?: string;
  prompt?: string;
  onView: (next: CloudLogsView) => void;
  onSession: (id: string) => void;
}) {
  const { loaded, gcp, refresh, logs } = useCloudLogsConfig();
  const asks = useCommand('logs.asks');
  const [saving, setSaving] = useState(false);
  const { mode } = props;
  const [origin, setOrigin] = useState<{ title: string; view: CloudLogsView }>();
  const { recent, remember } = useRecentQueries(gcp?.projects.join(','));
  // Kept filters a setup change made stale (a removed env or project) fall back: the view is
  // rewritten once with what is left, and a note says what changed until the next choice.
  const restored = gcp
    ? restoredFilters(props.filters, gcp)
    : { filters: props.filters, notes: [] as string[] };
  const [notes, setNotes] = useState<string[]>([]);
  const rewrite = useEffectEvent(() =>
    props.onView({ mode, query: restored.filters, ask: props.ask }),
  );
  const stale = restored.notes.join('\n');
  const [lastStale, setLastStale] = useState('');
  if (stale !== lastStale) {
    setLastStale(stale);
    if (stale) setNotes(restored.notes);
  }
  // The workspace owns the view, and other screens write it too: it hears what is left.
  useEffect(() => {
    if (stale) rewrite();
  }, [stale]);
  if (!loaded) return <CenteredState message="Loading" />;
  const library = (
    <CloudQueryLibrary
      view={{ mode, query: restored.filters, ask: props.ask }}
      recent={recent}
      onView={(view) => {
        setOrigin(undefined);
        if (!view.ask) remember(view.query);
        props.onView(view);
      }}
    />
  );
  if (!gcp)
    return (
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="flex justify-end">{library}</div>
        <CloudSetupPanel onSaved={() => void refresh()} />
      </div>
    );
  const env = restored.filters.env ?? Object.keys(gcp.envs)[0];
  // The env is resolved once, so both views and the bar agree on it.
  const filters = { ...restored.filters, env };
  // Keep the originating group and conversation mounted even if Explorer changes its range.
  const errorFilters =
    origin && mode === 'explorer'
      ? { ...origin.view.query, env: origin.view.query.env ?? Object.keys(gcp.envs)[0] }
      : filters;
  const go = (next: Partial<CloudLogsView>) => {
    setNotes([]);
    props.onView({ mode, query: restored.filters, ask: props.ask, ...next });
  };
  const back = () => {
    if (origin) go(origin.view);
    else go({ mode: 'errors' });
    setOrigin(undefined);
  };
  return (
    <section aria-label="Cloud Logs" className="flex min-h-0 min-w-0 flex-1 flex-col gap-4">
      <CloudFilterBar
        gcp={gcp}
        mask={logs?.mask !== false}
        mode={mode}
        filters={restored.filters}
        env={env}
        onMode={(next) => (next === 'errors' ? back() : go({ mode: next }))}
        onFilters={(query) => go({ query })}
        library={library}
        actions={
          mode === 'explorer' && (
            <Button size="sm" variant="ghost" onClick={() => setSaving(true)}>
              <BookmarkPlus aria-hidden /> Save as view
            </Button>
          )
        }
      />
      {mode === 'explorer' && origin && (
        <div className="-my-2 flex min-w-0 items-center gap-2">
          <Button size="sm" variant="ghost" onClick={back}>
            <ArrowLeft aria-hidden /> Back to error
          </Button>
          <span className="truncate text-xs text-muted-foreground" title={origin.title}>
            {origin.title}
          </span>
        </div>
      )}
      {notes.length > 0 && (
        <Muted size="xs" role="status" className="-mt-2 text-state-waiting">
          {notes.join(' ')}
        </Muted>
      )}
      {mode === 'errors' && env !== undefined && env !== ALL_ENVS && (
        <Muted size="xs" className="-mt-2">
          Errors in {env}, grouped from its logs. Google Cloud reports New and Back again across all
          environments.
        </Muted>
      )}
      <KeptScreen shown={mode === 'errors'}>
        <CloudErrorsPanel
          filters={errorFilters}
          reading={`${projectsLabel(gcp.projects)}${env && env !== ALL_ENVS ? ` ${env}` : ''}`}
          onAsked={() => void asks.refreshEverywhere()}
          onExplore={(query, group) => {
            setOrigin({
              title: plainTitle(group.message),
              view: { mode: 'errors', query: restored.filters, ask: props.ask },
            });
            go({ mode: 'explorer', query, ask: undefined });
          }}
          onSession={props.onSession}
        />
      </KeptScreen>
      <KeptScreen shown={mode === 'explorer'}>
        <CloudExplorerPanel
          key={props.ask ?? 'new'}
          filters={filters}
          conversation={asks.data?.asks.find((a) => a.id === props.ask)}
          draft={props.prompt}
          showConversation={Boolean(props.ask || props.prompt)}
          onFilters={(query) => {
            remember(query);
            go({ query });
          }}
          onAsked={(asked) => {
            void asks.refreshEverywhere();
            go({ ask: asked.conversation, prompt: undefined });
          }}
          onNewConversation={() => go({ ask: undefined, prompt: undefined })}
          onSession={props.onSession}
        />
      </KeptScreen>
      {saving && <SaveViewDialog filters={restored.filters} onDone={() => setSaving(false)} />}
    </section>
  );
}

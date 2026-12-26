import type { CloudErrorGroup } from '@mesa/core';
import { ALL_ENVS, groupQuery, plainTitle } from '@mesa/core/browser';
import { BookmarkPlus } from 'lucide-react';
import { useEffect, useEffectEvent, useState } from 'react';
import { KeptScreen } from '@/components/layout/KeptScreen';
import { CenteredState } from '@/components/status/CenteredState';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import type { CloudFilters } from '@/lib/client/projects/logs';
import { useResetState } from '@/lib/useResetState';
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
  const { loaded, gcp, refresh } = useCloudLogsConfig();
  const asks = useCommand('logs.asks');
  const [saving, setSaving] = useState(false);
  const { mode } = props;
  // Keep recent searches in this window only, within the configured projects.
  const [recent, setRecent] = useResetState<CloudFilters[]>([], gcp?.projects.join(','));
  const remember = (query: CloudFilters) => {
    const { text, severity, filter } = query;
    const next = { text, severity, filter };
    if (text || severity || filter) {
      setRecent((items) =>
        [
          next,
          ...items.filter(
            (item) => item.text !== text || item.filter !== filter || item.severity !== severity,
          ),
        ].slice(0, 5),
      );
    }
  };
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
  const go = (next: Partial<CloudLogsView>) => {
    setNotes([]);
    props.onView({ mode, query: restored.filters, ask: props.ask, ...next });
  };
  const askAbout = (group: CloudErrorGroup) =>
    go({
      mode: 'explorer',
      query: {
        ...restored.filters,
        projects: [group.project],
        services: undefined,
        filter: groupQuery(group, gcp),
      },
      ask: undefined,
      prompt: `Explain this error and what likely causes it: ${plainTitle(group.message)}`,
    });
  return (
    <section aria-label="Cloud Logs" className="flex min-h-0 min-w-0 flex-1 flex-col gap-4">
      <CloudFilterBar
        gcp={gcp}
        mode={mode}
        filters={restored.filters}
        env={env}
        onMode={(next) => go({ mode: next })}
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
      {notes.length > 0 && (
        <Muted size="xs" role="status" className="-mt-2 text-state-waiting">
          {notes.join(' ')}
        </Muted>
      )}
      {mode === 'errors' && env !== undefined && env !== ALL_ENVS && (
        <Muted size="xs" className="-mt-2">
          Errors in {env}, grouped from its logs; New, Back again and all-env counts from Error
          Reporting.
        </Muted>
      )}
      <KeptScreen shown={mode === 'errors'}>
        <CloudErrorsPanel
          filters={filters}
          reading={`${projectsLabel(gcp.projects)}${env && env !== ALL_ENVS ? ` ${env}` : ''}`}
          onAsk={askAbout}
          onExplore={(query) => go({ mode: 'explorer', query, ask: undefined })}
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

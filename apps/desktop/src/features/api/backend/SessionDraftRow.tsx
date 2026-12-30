import type { ApiDraft } from '@mesa/core/browser';
import { Boxes } from 'lucide-react';
import { use } from 'react';
import { Notice } from '@/components/status/Notice';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import { OpenSessionDraft } from '../sessionDraft';
import { DraftSources } from './DraftSources';
import { GenerationNotes } from './GenerationNotes';
import { type DraftTarget, useSessionDraft } from './useSessionDraft';

function serverText({ server, collection }: ApiDraft) {
  if (server) return `${server.url} ${server.running ? '(running)' : '(not running)'}`;
  return collection.requests.some((r) => r.url.startsWith('{{baseUrl}}'))
    ? 'No local server found'
    : undefined;
}

/** The unsent requests Mesa prepared from the session's backend changes. */
export function SessionDraftRow(props: DraftTarget & { onLogs?: () => void }) {
  const open = use(OpenSessionDraft);
  const { project, session, checkout, onLogs } = props;
  const { machine } = usePlace();
  const { result, paused, pause, remember } = useSessionDraft(props, machine);
  const failed = result && 'error' in result ? result.error : undefined;
  const draft = result && !('error' in result) && result.sources.length ? result : undefined;
  if (failed) return <Notice title="Cannot prepare API requests">{failed}</Notice>;
  // A paused session stays listed, or nothing could resume it.
  if (!draft && !paused) return null;
  const server = draft && serverText(draft);
  const show = (backend: ApiDraft) => {
    const { collection, warnings, owners, sources } = backend;
    open?.({
      rememberOwners: remember(owners),
      session,
      project,
      checkout,
      file: sources.map((s) => s.path).join(', '),
      backend,
      data: { collections: [collection], environments: [], warnings },
    });
  };
  return (
    <section
      aria-label="Session API requests"
      className="max-h-36 shrink-0 overflow-auto border-b bg-panel px-3 py-1.5 text-xs"
    >
      <div className="flex flex-wrap items-center gap-2">
        {draft && Boolean(draft.collection.requests.length || draft.retired.length) && (
          <Button variant="outline" size="sm" onClick={() => show(draft)}>
            <Boxes /> Open in API Studio
          </Button>
        )}
        <span role="status">
          {draft
            ? `${draft.collection.requests.length} unsent, ${draft.created} created, ${draft.changed} changed, ${draft.retired.length} retired`
            : 'API request refresh is paused'}
        </span>
        <span className="min-w-0 truncate text-muted-foreground" title={checkout}>
          {machine ?? 'This Mac'} / {project} / {checkout ?? 'Project root'}
        </span>
        {server && <span className="min-w-0 truncate font-mono">{server}</span>}
        {onLogs && (
          <Button size="sm" variant="ghost" onClick={onLogs}>
            Logs
          </Button>
        )}
        <Button size="sm" variant="ghost" className="ml-auto" onClick={() => pause(!paused)}>
          {paused ? 'Resume refresh' : 'Pause refresh'}
        </Button>
      </div>
      {draft && (
        <div className="flex flex-wrap items-center gap-1 text-muted-foreground">
          <DraftSources sources={draft.sources} session={session} />
          <GenerationNotes warnings={draft.warnings} />
        </div>
      )}
    </section>
  );
}

import { Boxes } from 'lucide-react';
import { use } from 'react';
import { Notice } from '@/components/status/Notice';
import { Button } from '@/components/ui/button';
import { SessionFilesContext } from '@/features/sessions/pane/files/sessionFiles';
import { usePlace } from '@/lib/place/usePlace';
import { OpenSessionDraft } from './sessionDraft';
import { type DraftTarget, useSessionDraft } from './useSessionDraft';

type Props = DraftTarget & { onLogs?: () => void };

export function SessionDraftPanel(props: Props) {
  const open = use(OpenSessionDraft);
  const { machine } = usePlace();
  if (!open) return null;
  return (
    <DraftRow
      key={JSON.stringify([machine, props.session, props.project, props.checkout, props.branch])}
      {...props}
    />
  );
}

function DraftRow(props: Props) {
  const open = use(OpenSessionDraft);
  const files = use(SessionFilesContext);
  const { project, session, onLogs } = props;
  const { machine } = usePlace();
  const { result, paused, pause, remember } = useSessionDraft(props, machine);
  if (!result) return null;
  if ('error' in result) return <Notice title="Cannot prepare API requests">{result.error}</Notice>;
  const { collection, warnings, created, changed, retired, sources } = result;
  if (!sources.length) return null;
  const count = collection.requests.length;
  const file = sources.map((s) => s.path).join(', ');
  return (
    <section
      aria-label="Session API requests"
      className="max-h-36 shrink-0 overflow-auto border-b bg-panel px-3 py-1.5 text-xs"
    >
      <div className="flex flex-wrap items-center gap-2">
        {Boolean(count || retired.length) && (
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              const rememberOwners = remember(result.owners);
              open?.({
                rememberOwners,
                session,
                project,
                checkout: props.checkout,
                file,
                backend: result,
                data: { collections: [collection], environments: [], warnings },
              });
            }}
          >
            <Boxes /> Open in API Studio
          </Button>
        )}
        <span role="status">
          {count} unsent, {created} created, {changed} changed, {retired.length} retired
        </span>
        <span className="min-w-0 truncate text-muted-foreground" title={props.checkout}>
          {machine ?? 'This Mac'} / {project} / {props.checkout ?? 'Project root'}
        </span>
        {onLogs && (
          <Button size="sm" variant="ghost" onClick={onLogs}>
            Logs
          </Button>
        )}
        <Button size="sm" variant="ghost" className="ml-auto" onClick={() => pause(!paused)}>
          {paused ? 'Resume refresh' : 'Pause refresh'}
        </Button>
      </div>
      <div className="flex flex-wrap items-center gap-1 text-muted-foreground">
        {sources.map(({ path, revision, deleted }) => (
          <div key={path} className="flex min-w-0 items-center gap-1">
            <Button
              variant="link"
              size="sm"
              className="min-w-0"
              disabled={!files || deleted}
              onClick={() => files?.open(session, { path })}
              title={path}
            >
              <span className="truncate">{path}</span>
            </Button>
            {revision && (
              <span className="font-mono" title={revision}>
                {revision.slice(0, 8)}
              </span>
            )}
            {deleted
              ? 'Deleted'
              : files && (
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => files.open(session, { path, view: 'changes' })}
                  >
                    Diff
                  </Button>
                )}
          </div>
        ))}
        {warnings.length === 1 && <span>{warnings[0]}</span>}
        {warnings.length > 1 && (
          <details className="min-w-0">
            <summary className="cursor-pointer rounded-sm focus-visible:ring-2 focus-visible:ring-ring">
              {warnings[0]} ({warnings.length - 1} more)
            </summary>
            {warnings.slice(1).map((warning) => (
              <p key={warning}>{warning}</p>
            ))}
          </details>
        )}
      </div>
    </section>
  );
}

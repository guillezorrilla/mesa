import { Boxes } from 'lucide-react';
import { use } from 'react';
import { Notice } from '@/components/status/Notice';
import { Button } from '@/components/ui/button';
import { SessionFilesContext } from '@/features/sessions/pane/files/sessionFiles';
import { usePlace } from '@/lib/place/usePlace';
import { copyDraft, OpenSessionDraft } from './sessionDraft';
import { type HandoffFile, useSessionHandoff } from './sharing/useSessionHandoff';
import { type DraftTarget, useSessionDraft } from './useSessionDraft';

type Props = DraftTarget & { onLogs?: () => void };

export function SessionDraftPanel(props: Props) {
  const open = use(OpenSessionDraft);
  const { machine } = usePlace();
  if (!open) return null;
  const { session, project, checkout, branch, changes } = props;
  const target = JSON.stringify([machine, session, project, checkout, branch]);
  const files = changes.filter(
    (change) =>
      !change.conflicted &&
      change.index !== 'D' &&
      change.workingTree !== 'D' &&
      /\.mesa-api\.json$/i.test(change.path),
  );
  return (
    <>
      <DraftRow key={target} {...props} />
      {files.length > 0 && (
        <div className="max-h-36 shrink-0 overflow-auto border-b px-3 py-2">
          {files.slice(0, 4).map(({ path }) => (
            <HandoffRow key={JSON.stringify([target, path])} {...props} path={path} />
          ))}
          {files.length > 4 && (
            <p className="text-xs text-muted-foreground">
              Showing the first four changed handoffs.
            </p>
          )}
        </div>
      )}
    </>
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

function HandoffRow(props: HandoffFile) {
  const open = use(OpenSessionDraft);
  const result = useSessionHandoff(props);
  if (!result)
    return <p className="truncate text-xs text-muted-foreground">Reading {props.path}...</p>;
  if ('error' in result)
    return (
      <p className="truncate text-xs text-muted-foreground" title={result.error}>
        {props.path} - {result.error}
      </p>
    );
  const count = result.data.collections.reduce((n, c) => n + c.requests.length, 0);
  return (
    <div className="grid gap-1">
      <span className="truncate text-xs text-muted-foreground" title={props.path}>
        {props.path}
      </span>
      <Button
        variant="outline"
        size="sm"
        className="justify-start"
        onClick={() => open?.(copyDraft(result))}
      >
        <Boxes />
        Open in API Studio{' '}
        <span className="ml-auto text-muted-foreground">
          {count} {count === 1 ? 'request' : 'requests'}
        </span>
      </Button>
    </div>
  );
}

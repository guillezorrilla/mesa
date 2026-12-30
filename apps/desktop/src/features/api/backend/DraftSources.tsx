import type { ApiDraft } from '@mesa/core/browser';
import { use } from 'react';
import { Button } from '@/components/ui/button';
import { SessionFilesContext } from '@/features/sessions/pane/files/sessionFiles';

/** The files the requests came from, each with its revision and diff in the session. */
export function DraftSources({
  sources,
  session,
}: {
  sources: ApiDraft['sources'];
  session: string;
}) {
  const files = use(SessionFilesContext);
  return sources.map(({ path, revision, deleted }) => (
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
  ));
}

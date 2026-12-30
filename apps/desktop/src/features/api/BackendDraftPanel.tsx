import { Button } from '@/components/ui/button';
import type { useBackendDraft } from './useBackendDraft';

export function BackendDraftPanel({
  draft,
  onSession,
}: {
  draft: NonNullable<ReturnType<typeof useBackendDraft>>;
  onSession: (id: string) => void;
}) {
  const { source, file, review, resolve, undo, fork, warnings, detached, toggleLink } = draft;
  const { head } = source;
  return (
    <section
      aria-label="Backend draft"
      className="max-h-48 shrink-0 overflow-auto border-b bg-panel px-4 py-1.5 text-xs"
    >
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="link" size="xs" onClick={() => onSession(source.session)}>
          Source session
        </Button>
        <span title={file} className="min-w-0 truncate">
          {file}
        </span>
        {head && (
          <span className="font-mono text-muted-foreground" title={head}>
            HEAD {head.slice(0, 8)}
          </span>
        )}
        {undo && (
          <Button variant="outline" size="xs" onClick={undo}>
            Undo update
          </Button>
        )}
        {fork && (
          <Button variant="ghost" size="xs" onClick={fork}>
            Fork draft
          </Button>
        )}
        <Button variant="ghost" size="xs" onClick={toggleLink}>
          {detached ? 'Reconnect draft' : 'Detach'}
        </Button>
        {warnings.length > 0 && (
          <details className="min-w-0">
            <summary className="cursor-pointer rounded-sm focus-visible:ring-2 focus-visible:ring-ring">
              {warnings.length} {warnings.length === 1 ? 'generation note' : 'generation notes'}
            </summary>
            {warnings.map((warning) => (
              <p key={warning}>{warning}</p>
            ))}
          </details>
        )}
      </div>
      {review.map((item) => (
        <div
          key={item.mine.id}
          className="flex flex-wrap items-center gap-2 bg-background px-2 py-1"
        >
          <span>
            {item.mine.name}{' '}
            {item.incoming
              ? 'changed. Your edits are intact.'
              : 'retired. Your request is still here.'}
          </span>
          {item.incoming && (
            <details className="min-w-0">
              <summary className="cursor-pointer rounded-sm focus-visible:ring-2 focus-visible:ring-ring">
                Review update
              </summary>
              <p>Accept keeps your edited parameters, body, headers, settings and tests.</p>
              <pre className="overflow-auto">{JSON.stringify(item.incoming, null, 2)}</pre>
            </details>
          )}
          <Button variant="outline" size="xs" onClick={() => resolve(item, false)}>
            Keep mine
          </Button>
          <Button variant="ghost" size="xs" onClick={() => resolve(item, true)}>
            {item.incoming ? 'Accept update' : 'Remove retired request'}
          </Button>
        </div>
      ))}
    </section>
  );
}

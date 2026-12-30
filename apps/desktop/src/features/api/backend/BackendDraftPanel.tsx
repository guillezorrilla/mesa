import { useLayoutEffect, useRef } from 'react';
import { Button } from '@/components/ui/button';
import { GenerationNotes } from './GenerationNotes';
import { ReviewRow } from './ReviewRow';
import type { useBackendDraft } from './useBackendDraft';

/** Where a checkout's collection comes from, and what waits for a decision. */
export function BackendDraftPanel({
  draft,
  onSession,
}: {
  draft: NonNullable<ReturnType<typeof useBackendDraft>>;
  onSession: (id: string) => void;
}) {
  const { source, file, review, resolve, undo, fork, warnings, note, detached, toggleLink } = draft;
  const { head, baseUrl } = source;
  const panel = useRef<HTMLElement>(null);
  const waiting = useRef(review.length);
  // Settling an update removes its buttons, which would drop the keyboard's place.
  useLayoutEffect(() => {
    if (review.length < waiting.current && document.activeElement === document.body)
      panel.current?.focus();
    waiting.current = review.length;
  }, [review.length]);
  return (
    <section
      ref={panel}
      tabIndex={-1}
      aria-label="Backend draft"
      className="max-h-48 shrink-0 overflow-auto border-b bg-panel px-4 py-1.5 text-xs outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset"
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
        {baseUrl && <span className="min-w-0 truncate font-mono">{baseUrl}</span>}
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
        <GenerationNotes warnings={warnings} />
      </div>
      {note && <p className="break-words py-1 text-muted-foreground">{note}</p>}
      {review.length > 0 && (
        <ul aria-label="Updates to review" className="grid gap-1 py-1">
          {review.map((item) => (
            <ReviewRow key={item.mine.id} item={item} resolve={resolve} />
          ))}
        </ul>
      )}
    </section>
  );
}

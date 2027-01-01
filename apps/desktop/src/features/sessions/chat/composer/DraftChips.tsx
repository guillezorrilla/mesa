import { Archive, ChevronDown, FileText, Quote, Trash2, X } from 'lucide-react';
import { useEffect, useEffectEvent, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import type { useDraft } from './useDraft';

export function DraftChips({ state }: { state: ReturnType<typeof useDraft> }) {
  const {
    draft: { files, quote, pastes, text },
    update,
  } = state;
  return (
    <div className="flex flex-wrap items-center gap-1 text-xs">
      {quote && (
        <div className="flex w-full items-center rounded-lg border-l-2 border-primary bg-background">
          <Button
            type="button"
            size="sm"
            variant="ghost"
            className="min-w-0 flex-1 justify-start"
            aria-label="Jump to quoted message"
            onClick={() => state.jump?.(quote.id)}
          >
            <Quote aria-hidden />
            <span className="truncate">{quote.text}</span>
          </Button>
          <IconButton icon={X} label="Remove quote" onClick={() => update({ quote: undefined })} />
        </div>
      )}
      {files.map((file) => (
        <span
          key={file.path}
          className="inline-flex max-w-full items-center gap-1 rounded-lg bg-background pl-2"
        >
          <FileText aria-hidden className="size-3" />
          <span className="truncate">{file.name}</span>
          <IconButton
            label={`Remove ${file.name}`}
            icon={X}
            onClick={() => update({ files: files.filter((f) => f !== file) })}
          />
        </span>
      ))}
      {pastes.map(({ token, body }) => (
        <Button
          type="button"
          size="sm"
          variant="outline"
          key={token}
          onClick={() => state.setText(text.replaceAll(token, () => body))}
        >
          Expand {token}
        </Button>
      ))}
    </div>
  );
}

const SAVED =
  'flex min-w-0 items-center gap-2 rounded-xl border bg-panel px-3 py-1 text-muted-foreground text-xs';
/** How long Undo is offered, and how long its row takes to close. */
const UNDO_MS = 5000;
const CLOSE_MS = 300;

function DiscardedDraft({ undo, forget }: { undo: () => void; forget: () => void }) {
  const [closing, close] = useState(false);
  const gone = useEffectEvent(forget);
  useEffect(() => {
    const timers = [
      window.setTimeout(() => close(true), UNDO_MS),
      window.setTimeout(() => gone(), UNDO_MS + CLOSE_MS),
    ];
    return () => timers.forEach(window.clearTimeout);
  }, []);
  return (
    <div
      inert={closing}
      style={{ transitionDuration: `${CLOSE_MS}ms` }}
      className={cn(
        'grid grid-rows-[1fr] ease-out motion-safe:transition-[grid-template-rows,opacity,margin]',
        // The margin takes back the gap above the composer, so nothing jumps once it is gone.
        closing && '-mb-2 grid-rows-[0fr] opacity-0',
      )}
    >
      <div className="min-h-0 overflow-hidden">
        <div className={SAVED}>
          <Archive className="size-3.5 shrink-0" aria-hidden />
          <span className="flex-1">Draft discarded</span>
          <Button type="button" size="xs" variant="ghost" onClick={undo}>
            Undo
          </Button>
        </div>
      </div>
    </div>
  );
}

export function SavedDraft({ state }: { state: ReturnType<typeof useDraft> }) {
  const { stash, undo } = state;
  if (!stash) return undo ? <DiscardedDraft undo={undo} forget={state.forget} /> : null;
  return (
    <div className={SAVED}>
      <Archive className="size-3.5 shrink-0" aria-hidden />
      <span className="shrink-0 font-medium text-foreground">Saved draft</span>
      <span className="min-w-0 flex-1 truncate">
        {stash.text || stash.quote?.text || stash.files.map((f) => f.name).join(', ')}
      </span>
      <Button
        variant="ghost"
        size="xs"
        type="button"
        aria-label={state.occupied ? 'Swap with stash' : 'Restore stash'}
        onClick={state.swap}
      >
        {state.occupied ? 'Swap' : 'Restore'}
      </Button>
      <IconButton
        label="Discard saved draft"
        icon={Trash2}
        size="icon-xs"
        onClick={state.discard}
      />
    </div>
  );
}

export function DraftButtons({ state }: { state: ReturnType<typeof useDraft> }) {
  return (
    <>
      {state.occupied && !state.stash && (
        <IconButton icon={Archive} label="Stash prompt (Cmd+S)" onClick={state.swap} />
      )}
      <IconButton
        icon={ChevronDown}
        label="Collapse composer"
        onClick={() => state.collapse(true)}
      />
    </>
  );
}

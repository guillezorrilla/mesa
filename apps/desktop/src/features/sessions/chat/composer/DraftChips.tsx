import { Archive, ChevronDown, FileText, Quote, Trash2, X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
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

export function SavedDraft({ state }: { state: ReturnType<typeof useDraft> }) {
  const { stash, undo } = state;
  if (!stash && !undo) return null;
  return (
    <div className="flex min-w-0 items-center gap-2 rounded-xl border bg-panel px-3 py-1 text-muted-foreground text-xs">
      <Archive className="size-3.5 shrink-0" aria-hidden />
      {stash ? (
        <>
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
        </>
      ) : (
        <>
          <span className="flex-1">Draft discarded</span>
          <Button type="button" size="xs" variant="ghost" onClick={undo}>
            Undo
          </Button>
        </>
      )}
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

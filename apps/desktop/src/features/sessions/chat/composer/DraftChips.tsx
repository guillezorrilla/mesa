import { Archive, ChevronDown, FileText, Quote, X } from 'lucide-react';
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
      {state.hasStash && (
        <Button variant="ghost" size="sm" type="button" onClick={state.swap}>
          <Archive aria-hidden />
          {state.occupied ? 'Swap with stash' : 'Restore stash'}
        </Button>
      )}
    </div>
  );
}

export function DraftButtons({ state }: { state: ReturnType<typeof useDraft> }) {
  return (
    <>
      {state.occupied && !state.hasStash && (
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

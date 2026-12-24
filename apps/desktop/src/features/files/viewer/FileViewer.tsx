import type { ShownFile } from '@mesa/core';
import { formatBytes } from '@mesa/core/browser';
import { ClipboardCopy, CodeXml, Copy, ExternalLink, FolderSearch } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { nameOf } from '@/features/git/changes/gitChanges';
import { ImageCanvas } from './ImageCanvas';
import { useViewerActions } from './useViewerActions';

/**
 * An open file that is not text: an image drawn on its canvas, or a card that says what it is, with
 * what the Mac can do with it. A large image is a card too, until the person asks for it.
 */
export function FileViewer(props: {
  file: ShownFile;
  /** Reads an image over the size limit. */
  onLoadAnyway: () => void;
  /** Opens an SVG as its text. */
  onSource: () => void;
}) {
  const { path, kind, type, size, bytes } = props.file;
  const { acting, away, copyPath, copyImage, reveal, launch } = useViewerActions(props.file);
  const name = nameOf(path);
  const actions = (
    <>
      {type === 'image/svg+xml' && (
        <IconButton label="Show the source" icon={CodeXml} onClick={props.onSource} />
      )}
      <IconButton label="Copy path" icon={Copy} disabled={acting} onClick={() => void copyPath()} />
      <IconButton
        label="Reveal in Finder"
        icon={FolderSearch}
        disabled={away}
        onClick={() => void reveal()}
      />
    </>
  );
  if (kind === 'image' && bytes !== undefined)
    return (
      <ImageCanvas name={name} type={type} size={size} bytes={bytes}>
        <IconButton
          label="Copy image"
          icon={ClipboardCopy}
          disabled={away}
          onClick={() => void copyImage()}
        />
        {actions}
      </ImageCanvas>
    );
  return (
    <div
      data-testid="file-card"
      className="flex flex-1 flex-col items-center justify-center gap-4 p-6 text-center"
    >
      <div className="max-w-full space-y-1">
        <p className="break-all font-medium">{name}</p>
        <p className="text-sm text-muted-foreground">
          {type}, {formatBytes(size)}
        </p>
      </div>
      <div className="flex flex-wrap items-center justify-center gap-2">
        {kind === 'image' && (
          <Button size="sm" onClick={props.onLoadAnyway}>
            Show this large image
          </Button>
        )}
        <Button size="sm" variant="outline" disabled={away} onClick={() => void launch()}>
          <ExternalLink aria-hidden /> Open in default app
        </Button>
        {actions}
      </div>
    </div>
  );
}

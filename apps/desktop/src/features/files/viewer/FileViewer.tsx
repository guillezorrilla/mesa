import type { ShownFile } from '@mesa/core';
import { formatBytes } from '@mesa/core/browser';
import { ExternalLink } from 'lucide-react';
import { type RefObject, Suspense } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { nameOf } from '@/features/git/changes/gitChanges';
import type { Place } from '../tabs/places';
import { ImageCanvas } from './ImageCanvas';
import { MediaViewer, PdfViewer } from './lazyViewers';
import { useViewerActions } from './useViewerActions';
import { ViewerActions } from './ViewerActions';

/** What the button that reads one over the size limit calls it. */
const LARGE: Partial<Record<ShownFile['kind'], string>> = {
  image: 'image',
  pdf: 'PDF',
  audio: 'sound',
  video: 'video',
};

/**
 * An open file that is not text: an image, a PDF, a sound or a film as itself, or a card that says
 * what it is. A large one is a card too, until the person asks for it.
 */
export function FileViewer(props: {
  file: ShownFile;
  place: RefObject<Place | null>;
  /** Reads one over the size limit. */
  onLoadAnyway: () => void;
}) {
  const { checkout, path, kind, type, size, bytes } = props.file;
  const where = { project: checkout.project, checkout: checkout.path, path };
  const { away, launch } = useViewerActions(where);
  const name = nameOf(path);
  const kept = { file: [where.project, where.checkout, path].join(':'), place: props.place };
  const launcher = (
    <Button size="sm" variant="outline" disabled={away} onClick={() => void launch()}>
      <ExternalLink aria-hidden /> Open in default app
    </Button>
  );
  if (bytes !== undefined && kind === 'image')
    return (
      <ImageCanvas name={name} image={{ type, bytes }} size={size} {...kept}>
        <ViewerActions file={where} copies />
      </ImageCanvas>
    );
  if (bytes !== undefined && kind === 'pdf')
    return (
      <Suspense fallback={<CenteredState message="Opening the PDF..." />}>
        <PdfViewer name={name} bytes={bytes} launch={launcher} {...kept}>
          <ViewerActions file={where} launches />
        </PdfViewer>
      </Suspense>
    );
  if (bytes !== undefined && (kind === 'audio' || kind === 'video'))
    return (
      <Suspense fallback={<CenteredState message="Opening the file..." />}>
        <MediaViewer name={name} kind={kind} media={{ type, bytes }} launch={launcher}>
          <ViewerActions file={where} launches />
        </MediaViewer>
      </Suspense>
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
        {LARGE[kind] && (
          <Button size="sm" onClick={props.onLoadAnyway}>
            Show this large {LARGE[kind]}
          </Button>
        )}
        {launcher}
        <ViewerActions file={where} />
      </div>
    </div>
  );
}

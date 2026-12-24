import type { ShownFile } from '@mesa/core';
import { formatBytes } from '@mesa/core/browser';
import { ClipboardCopy, Copy, ExternalLink, FolderSearch } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { said } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';
import { ImageCanvas } from './ImageCanvas';

/**
 * An open file that is not text: an image drawn on its canvas, or a card that says what it is, with
 * what the Mac can do with it. A large image is a card too, until the person asks for it.
 */
export function FileViewer(props: {
  file: ShownFile;
  /** Reads an image over the size limit. */
  onLoadAnyway: () => void;
}) {
  const { path, kind, type, size, bytes, checkout } = props.file;
  const where = { project: checkout.project, checkout: checkout.path, path };
  const run = useRun();
  const { acting, act } = useAct();
  const { clipboard } = usePlatform();
  // Finder, the clipboard's picture and the Mac's apps do not reach a machine's files.
  const { machine } = usePlace();
  const away = acting || machine !== undefined;
  const name = path.slice(path.lastIndexOf('/') + 1);
  const copyPath = () =>
    act(async () => {
      await clipboard.write(`${checkout.path}/${path}`);
      return said('Copied the path');
    });
  const reveal = () =>
    act(async () => {
      await run('files.reveal', where);
      return undefined;
    });
  const actions = (
    <>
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
      <ImageCanvas key={`${path}:${size}`} name={name} type={type} size={size} bytes={bytes}>
        <IconButton
          label="Copy image"
          icon={ClipboardCopy}
          disabled={away}
          onClick={() =>
            void act(async () => {
              const copied = await run('files.copy', { ...where, image: true });
              return copied && said(`Copied ${name}`);
            })
          }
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
        <Button
          size="sm"
          variant="outline"
          disabled={away}
          onClick={() =>
            void act(async () => {
              await run('files.launch', where);
              return undefined;
            })
          }
        >
          <ExternalLink aria-hidden /> Open in default app
        </Button>
        {actions}
      </div>
    </div>
  );
}

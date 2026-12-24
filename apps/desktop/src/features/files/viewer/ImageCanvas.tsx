import { formatBytes } from '@mesa/core/browser';
import { Maximize, Scan, ZoomIn, ZoomOut } from 'lucide-react';
import { type ReactNode, useCallback, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { fromBase64 } from '@/lib/bridge/bytes';

const STEP = 1.25;
const MIN = 0.05;
const MAX = 16;
/** Two greys of the theme in squares, so what is see-through reads as such. */
const CHECKER =
  'bg-[repeating-conic-gradient(var(--muted)_0_25%,var(--background)_0_50%)] bg-size-[16px_16px]';

/**
 * An image fitted to the space, or at a zoom, over a checker. It is drawn by an `<img>`, where an
 * SVG's scripts never run and what it links to is never fetched.
 */
export function ImageCanvas(props: {
  name: string;
  type: string;
  size: number;
  /** In base64. */
  bytes: string;
  /** The buttons at the end of its bar. */
  children: ReactNode;
}) {
  const { bytes, type } = props;
  const [pixels, setPixels] = useState<{ width: number; height: number }>();
  const [failed, setFailed] = useState(false);
  // None is fitted.
  const [zoom, setZoom] = useState<number>();
  const [fitted, setFitted] = useState(1);
  const draw = useCallback(
    (image: HTMLImageElement) => {
      image.src = URL.createObjectURL(new Blob([fromBase64(bytes)], { type }));
      return () => URL.revokeObjectURL(image.src);
    },
    [bytes, type],
  );
  const scale = zoom ?? fitted;
  const zoomBy = (by: number) => setZoom(Math.min(MAX, Math.max(MIN, scale * by)));
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center gap-0.5 border-b px-3 py-1">
        <p className="mr-auto truncate text-xs text-muted-foreground tabular-nums">
          {pixels && `${pixels.width} x ${pixels.height} px, `}
          {formatBytes(props.size)}
        </p>
        <IconButton label="Zoom out" icon={ZoomOut} onClick={() => zoomBy(1 / STEP)} />
        <span className="w-12 text-center text-xs text-muted-foreground tabular-nums">
          {Math.round(scale * 100)}%
        </span>
        <IconButton label="Zoom in" icon={ZoomIn} onClick={() => zoomBy(STEP)} />
        <IconButton
          label="Fit"
          icon={Maximize}
          active={zoom === undefined}
          onClick={() => setZoom(undefined)}
        />
        <IconButton
          label="Actual size"
          icon={Scan}
          active={zoom === 1}
          onClick={() => setZoom(1)}
        />
        {props.children}
      </div>
      {failed ? (
        <ErrorLine className="p-4">{props.name} could not be drawn as an image.</ErrorLine>
      ) : (
        <div
          className={`grid min-h-0 flex-1 overflow-auto p-4 ${zoom === undefined ? 'grid-cols-[minmax(0,1fr)] grid-rows-[minmax(0,1fr)]' : ''}`}
        >
          <img
            ref={draw}
            alt={props.name}
            className={`m-auto ${CHECKER} ${zoom === undefined ? 'max-h-full max-w-full object-contain' : 'max-w-none'}`}
            style={zoom === undefined || !pixels ? undefined : { width: pixels.width * zoom }}
            onLoad={({ currentTarget: image }) => {
              const { naturalWidth: width, naturalHeight: height } = image;
              setPixels({ width, height });
              if (zoom === undefined && width) setFitted(image.clientWidth / width);
            }}
            onError={() => setFailed(true)}
          />
        </div>
      )}
    </div>
  );
}

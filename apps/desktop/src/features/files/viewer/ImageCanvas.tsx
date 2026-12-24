import { formatBytes } from '@mesa/core/browser';
import { type ReactNode, type RefObject, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import type { Place } from '../tabs/places';
import { BytesImage } from './BytesImage';
import { CHECKER } from './checker';
import { HeaderControls } from './HeaderControls';
import type { Content } from './useObjectUrl';
import { fitWhole, type Size, useZoom } from './zoom/useZoom';
import { ZoomControls } from './zoom/ZoomControls';
import { ZoomPane } from './zoom/ZoomPane';

/** An image fitted to the space, or at a zoom, over a checker where it is see-through. */
export function ImageCanvas(props: {
  name: string;
  image: Content;
  /** In bytes; none for one Mesa drew itself, which has no checker either. */
  size?: number;
  /** What its zoom is kept for. */
  file?: string;
  place?: RefObject<Place | null>;
  /** Its other controls, after the zoom. */
  children?: ReactNode;
}) {
  const { name, image, size } = props;
  const [pixels, setPixels] = useState<Size>();
  const drawn = image.text ?? image.bytes;
  const [failed, setFailed] = useState<string>();
  const zoom = useZoom({ file: props.file, size: pixels, fit: fitWhole, place: props.place });
  return (
    <>
      <HeaderControls>
        {size !== undefined && (
          <span className="mr-2 hidden whitespace-nowrap text-muted-foreground text-xs tabular-nums @3xl:inline">
            {pixels && `${pixels.width} x ${pixels.height} px, `}
            {formatBytes(size)}
          </span>
        )}
        <ZoomControls zoom={zoom} />
        {props.children}
      </HeaderControls>
      <ZoomPane zoom={zoom} label={name} drags className="p-4">
        {failed === drawn ? (
          <ErrorLine>{name} could not be drawn as an image.</ErrorLine>
        ) : (
          <div ref={zoom.sheet} className="m-auto">
            <BytesImage
              {...image}
              alt={name}
              draggable={false}
              className={size === undefined ? 'max-w-none' : `max-w-none ${CHECKER}`}
              style={
                pixels && { width: pixels.width * zoom.scale, height: pixels.height * zoom.scale }
              }
              onLoad={({ currentTarget: { naturalWidth: width, naturalHeight: height } }) =>
                width && setPixels({ width, height })
              }
              onError={() => setFailed(drawn)}
            />
          </div>
        )}
      </ZoomPane>
    </>
  );
}

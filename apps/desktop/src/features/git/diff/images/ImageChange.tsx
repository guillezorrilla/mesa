import type { ShownFile } from '@mesa/core';
import { formatBytes } from '@mesa/core/browser';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { BytesImage } from '@/features/files/viewer/BytesImage';
import { CHECKER } from '@/features/files/viewer/checker';
import { useOptional } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import type { DiffFile } from '../diffFiles';
import { ImageOverlay } from './ImageOverlay';
import { type ImageSide, type ImageSource, imageSides } from './imageSides';

const WAYS = [
  ['beside', 'Side by side'],
  ['swipe', 'Swipe'],
  ['onion', 'Onion skin'],
] as const;
export type ImageWay = (typeof WAYS)[number][0];

/** A changed image: both sides, beside or over each other, or the one side an added or removed one has. */
export function ImageChange(props: { file: DiffFile; source: ImageSource }) {
  const { before, after } = imageSides(props.file, props.source);
  return (
    <div className="@container p-3">
      {before && after ? (
        <BothSides before={before} after={after} />
      ) : (
        <>
          {before && <OneSide side={before} name="Removed" />}
          {after && <OneSide side={after} name="Added" />}
        </>
      )}
    </div>
  );
}

function BothSides(props: { before: ImageSide; after: ImageSide }) {
  const [way, setWay] = useState<ImageWay>('beside');
  return (
    <>
      <SegmentedControl
        label="How the images compare"
        className="mx-auto mb-3 w-fit"
        options={WAYS}
        value={way}
        onChange={setWay}
      />
      {way === 'beside' ? (
        <div className="grid grid-cols-[minmax(0,1fr)] gap-3 @lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
          <OneSide side={props.before} name="Before" />
          <OneSide side={props.after} name="After" />
        </div>
      ) : (
        <Over before={props.before} after={props.after} way={way} />
      )}
    </>
  );
}

function Over(props: { before: ImageSide; after: ImageSide; way: 'swipe' | 'onion' }) {
  const before = useOptional('files.show', props.before);
  const after = useOptional('files.show', props.after);
  if (!drawable(before.data) || !drawable(after.data))
    return <Unread read={drawable(before.data) ? after : before} />;
  return <ImageOverlay before={before.data} after={after.data} way={props.way} />;
}

export type Drawable = ShownFile & { bytes: string };
const drawable = (shown: ShownFile | undefined): shown is Drawable => shown?.bytes !== undefined;

/** One side's image, with its size in pixels and in bytes. */
function OneSide(props: { side: ImageSide; name: string }) {
  const read = useOptional('files.show', props.side);
  const [pixels, setPixels] = useState('');
  if (!drawable(read.data)) return <Unread read={read} />;
  const { bytes, type, size } = read.data;
  return (
    <figure className="min-w-0">
      <BytesImage
        bytes={bytes}
        type={type}
        alt={`${props.name}: ${props.side.path}`}
        className={cn(CHECKER, 'mx-auto max-h-[60vh] max-w-full object-contain')}
        onLoad={({ currentTarget: { naturalWidth, naturalHeight } }) =>
          setPixels(`${naturalWidth} by ${naturalHeight}, `)
        }
      />
      <figcaption className="mt-2 text-xs text-muted-foreground tabular-nums">
        {props.name}, {pixels}
        {formatBytes(size)}
      </figcaption>
    </figure>
  );
}

/** What stands for a side that is not drawn: still read, not readable, or too large. */
function Unread({ read }: { read: { data?: ShownFile; error?: { message: string } } }) {
  if (read.error) return <ErrorLine>{read.error.message}</ErrorLine>;
  return (
    <Muted size="xs">
      {read.data
        ? `${formatBytes(read.data.size)}, too large to show here.`
        : 'Reading the image...'}
    </Muted>
  );
}

import { useState } from 'react';
import { BytesImage } from '@/features/files/viewer/BytesImage';
import { CHECKER } from '@/features/files/viewer/checker';
import type { Drawable } from './ImageChange';

/** The new image over the old one: up to a line that is dragged across, or faded in. */
export function ImageOverlay(props: { before: Drawable; after: Drawable; way: 'swipe' | 'onion' }) {
  const { before, after, way } = props;
  const [at, setAt] = useState(50);
  const swipe = way === 'swipe';
  const layer = `${CHECKER} max-h-[60vh] w-full object-contain [grid-area:1/1]`;
  return (
    <div className="mx-auto w-fit max-w-full">
      <div className="relative grid grid-cols-[minmax(0,1fr)]">
        <BytesImage {...sideOf(before)} alt="Before" className={layer} />
        <BytesImage
          {...sideOf(after)}
          alt="After"
          className={layer}
          style={swipe ? { clipPath: `inset(0 0 0 ${at}%)` } : { opacity: at / 100 }}
        />
        {swipe && (
          <span
            aria-hidden
            className="pointer-events-none absolute inset-y-0 w-0.5 -translate-x-1/2 bg-ring"
            style={{ left: `${at}%` }}
          />
        )}
      </div>
      <label className="mt-3 flex items-center gap-3 text-xs text-muted-foreground">
        Before
        <input
          type="range"
          min={0}
          max={100}
          value={at}
          aria-label={swipe ? 'Where the new image starts' : 'How much of the new image shows'}
          className="min-w-40 flex-1 accent-primary"
          onChange={(event) => setAt(Number(event.target.value))}
        />
        After
      </label>
    </div>
  );
}

const sideOf = ({ bytes, type }: Drawable) => ({ bytes, type });

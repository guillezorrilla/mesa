import type { ComponentProps } from 'react';
import { fromBase64 } from '@/lib/bridge/bytes';

/** An image Mesa read, in base64. An `<img>` runs no script of an SVG and fetches nothing it links to. */
export function BytesImage({
  bytes,
  type,
  ...props
}: { bytes: string; type: string } & ComponentProps<'img'>) {
  const draw = (image: HTMLImageElement) => {
    image.src = URL.createObjectURL(new Blob([fromBase64(bytes)], { type }));
    return () => URL.revokeObjectURL(image.src);
  };
  // biome-ignore lint/a11y/useAltText: each caller passes its own.
  return <img ref={draw} {...props} />;
}

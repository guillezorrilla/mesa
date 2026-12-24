import type { ComponentProps } from 'react';
import { fromBase64 } from '@/lib/bridge/bytes';
import { cn } from '@/lib/utils';

/** Two greys of the theme in squares, so what is see-through reads as such. */
const CHECKER =
  'bg-[repeating-conic-gradient(var(--muted)_0_25%,var(--background)_0_50%)] bg-size-[16px_16px]';

/**
 * An image from its bytes (base64), over a checker. It is drawn by an `<img>`, where an SVG's
 * scripts never run and what it links to is never fetched.
 */
export function BytesImage({
  bytes,
  type,
  className,
  ...props
}: { bytes: string; type: string; alt: string } & Omit<ComponentProps<'img'>, 'ref' | 'src'>) {
  const draw = (image: HTMLImageElement) => {
    image.src = URL.createObjectURL(new Blob([fromBase64(bytes)], { type }));
    return () => URL.revokeObjectURL(image.src);
  };
  // biome-ignore lint/a11y/useAltText: `alt` is in the props, and required.
  return <img ref={draw} className={cn(CHECKER, className)} {...props} />;
}

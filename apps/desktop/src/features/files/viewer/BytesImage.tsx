import { type ComponentProps, useRef } from 'react';
import { type Content, useObjectUrl } from './useObjectUrl';

/** An image Mesa holds. An `<img>` runs no script of an SVG and fetches nothing it links to. */
export function BytesImage({
  bytes,
  text,
  type,
  ...props
}: Content & Omit<ComponentProps<'img'>, 'src' | 'ref'>) {
  const image = useRef<HTMLImageElement>(null);
  useObjectUrl(image, text === undefined ? { type, bytes } : { type, text });
  // biome-ignore lint/a11y/useAltText: each caller passes its own.
  return <img ref={image} {...props} />;
}

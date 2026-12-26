import { BytesImage } from './BytesImage';

/** An image inside a text, fitted to it; a click opens it. */
export function TextImage(props: { bytes: string; type: string; alt: string; onOpen: () => void }) {
  return (
    <button
      type="button"
      title="Open the image"
      className="inline-block max-w-full rounded-md outline-none focus-visible:ring-[3px] focus-visible:ring-ring/80"
      onClick={props.onOpen}
    >
      <BytesImage
        bytes={props.bytes}
        type={props.type}
        alt={props.alt}
        className="max-h-[60vh] max-w-full rounded-md object-contain"
      />
    </button>
  );
}

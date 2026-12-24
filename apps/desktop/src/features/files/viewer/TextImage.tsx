import type { ReactNode } from 'react';
import { useOptional } from '@/lib/calls/useCommand';
import type { FileTarget } from '../tabs/tab';
import { BytesImage } from './BytesImage';

/** An image inside a text, fitted to it; a click opens it. */
export function TextImage(props: { bytes: string; type: string; alt: string; onOpen: () => void }) {
  return (
    <button
      type="button"
      title="Open the image"
      className="inline-block max-w-full rounded-md outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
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

/** The image at a path of a checkout, inside a text; `children` when it is none, or not there. */
export function FileImage(props: {
  project: string;
  file: FileTarget;
  alt: string;
  onOpen: () => void;
  children: ReactNode;
}) {
  const { checkout, path } = props.file;
  const { data } = useOptional('files.show', { project: props.project, checkout, path });
  if (data?.kind !== 'image' || data.bytes === undefined) return props.children;
  return <TextImage bytes={data.bytes} type={data.type} alt={props.alt} onOpen={props.onOpen} />;
}

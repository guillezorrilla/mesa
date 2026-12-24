import type { ReactNode, RefObject } from 'react';
import type { Place } from '../tabs/places';
import { ImageCanvas } from './ImageCanvas';

/** An SVG drawn from its text, so an edit shows before it is saved. */
export function SvgViewer(props: {
  name: string;
  text: string;
  file: string;
  place: RefObject<Place | null>;
  children: ReactNode;
}) {
  return (
    <ImageCanvas
      name={props.name}
      image={{ type: 'image/svg+xml', text: props.text }}
      size={new Blob([props.text]).size}
      file={props.file}
      place={props.place}
    >
      {props.children}
    </ImageCanvas>
  );
}

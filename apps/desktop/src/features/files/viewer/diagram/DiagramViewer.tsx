import type { RefObject } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import type { Place } from '../../tabs/places';
import { ImageCanvas } from '../ImageCanvas';
import { DiagramError } from './DiagramError';
import { useDiagram } from './useDiagram';

/** A Mermaid file as its diagram, an image to zoom and to drag around. */
export function DiagramViewer(props: {
  name: string;
  text: string;
  file: string;
  place: RefObject<Place | null>;
}) {
  const { name, text } = props;
  const drawn = useDiagram(text);
  if (!drawn) return <CenteredState message="Drawing the diagram..." />;
  if ('error' in drawn)
    return (
      <div className="min-h-0 flex-1 overflow-auto p-4">
        <DiagramError text={text} error={drawn.error} />
      </div>
    );
  return (
    <ImageCanvas
      name={name}
      image={{ type: 'image/svg+xml', text: drawn.svg }}
      file={props.file}
      place={props.place}
    />
  );
}

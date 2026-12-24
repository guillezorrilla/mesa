import { useRef } from 'react';
import { useSeen } from '@/components/text/markdown/useSeen';
import { BytesImage } from '../BytesImage';
import { DiagramError } from './DiagramError';
import { useDiagram } from './useDiagram';

/** A `mermaid` block of a text as its diagram, drawn once it is on the screen; its text until then. */
export function InlineDiagram({ text }: { text: string }) {
  const block = useRef<HTMLDivElement>(null);
  const drawn = useDiagram(text, useSeen(block));
  return (
    <div ref={block}>
      {!drawn ? (
        <pre>{text}</pre>
      ) : 'error' in drawn ? (
        <DiagramError text={text} error={drawn.error} />
      ) : (
        <BytesImage
          type="image/svg+xml"
          text={drawn.svg}
          alt="Diagram"
          className="mx-auto max-w-full"
        />
      )}
    </div>
  );
}

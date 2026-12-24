import type { PDFDocumentProxy, PDFPageProxy } from 'pdfjs-dist/legacy/build/pdf.mjs';
import { type CSSProperties, useEffect, useRef, useState } from 'react';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';
import type { Size } from '../zoom/useZoom';
import { drawPage, layText } from './drawPage';
import { ACTUAL } from './openPdf';
import { useNear } from './useNear';

/** One page, painted while it is near the screen and let go when it is not. */
export function PdfPage(props: {
  document: PDFDocumentProxy;
  number: number;
  /** The first page's size, which it takes until its own is known. */
  size: Size;
  scale: number;
}) {
  const { document, number, scale } = props;
  const sheet = useRef<HTMLDivElement>(null);
  const picture = useRef<HTMLDivElement>(null);
  const words = useRef<HTMLDivElement>(null);
  const near = useNear(sheet);
  const [page, setPage] = useState<PDFPageProxy>();
  // Stretched while the zoom moves, and painted again when it rests.
  const painted = useDebouncedValue(scale, 150);
  useEffect(() => {
    if (!near) return;
    let shown = true;
    document.getPage(number).then(
      (read) => shown && setPage(read),
      () => undefined,
    );
    return () => {
      shown = false;
    };
  }, [near, document, number]);
  useEffect(() => {
    if (near && page && picture.current) return drawPage(page, picture.current, painted);
  }, [near, page, painted]);
  useEffect(() => {
    const [drawn, laid] = [picture.current, words.current];
    if (!near || !page || !drawn || !laid) return;
    const stop = layText(page, laid);
    return () => {
      stop();
      drawn.replaceChildren();
      laid.replaceChildren();
      // What pdf.js read to paint it, which it keeps until told.
      page.cleanup();
    };
  }, [near, page]);
  const { width, height } = props.size;
  return (
    <div
      ref={sheet}
      data-testid="pdf-page"
      className="relative shrink-0 bg-white shadow-sm ring-1 ring-border"
      style={
        {
          width: width * scale,
          height: height * scale,
          '--total-scale-factor': scale * ACTUAL,
        } as CSSProperties
      }
    >
      <div ref={picture} className="absolute inset-0" />
      <div ref={words} />
    </div>
  );
}

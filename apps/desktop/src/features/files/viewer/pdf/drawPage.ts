import { AnnotationMode, type PDFPageProxy, TextLayer } from 'pdfjs-dist/legacy/build/pdf.mjs';
import { ACTUAL } from './openPdf';

/**
 * The most pixels one page is drawn with, which is what WebKit gives a canvas.
 * shortcut: past it a page is stretched and looks soft; draw only the part on the screen when missed.
 */
const MOST_PIXELS = 16_777_216;

/** Draws `page` into `holder` at `scale`, in place of what it held once that is done. */
export function drawPage(page: PDFPageProxy, holder: HTMLElement, scale: number) {
  const { width, height } = page.getViewport({ scale: scale * ACTUAL });
  const dense = Math.min(window.devicePixelRatio || 1, Math.sqrt(MOST_PIXELS / (width * height)));
  const viewport = page.getViewport({ scale: scale * ACTUAL * dense });
  const canvas = document.createElement('canvas');
  canvas.width = Math.floor(viewport.width);
  canvas.height = Math.floor(viewport.height);
  canvas.className = 'block size-full';
  // Marks and filled fields are painted with the page; none is made an element, so no link or
  // button of the file is there to press.
  const task = page.render({ canvas, viewport, annotationMode: AnnotationMode.ENABLE });
  task.promise.then(
    () => holder.replaceChildren(canvas),
    // Cancelled, or a page that cannot be painted: what was there stays.
    () => undefined,
  );
  return () => task.cancel();
}

/** Lays the words of `page` over it, unseen, for the pointer to select. */
export function layText(page: PDFPageProxy, holder: HTMLElement) {
  const container = document.createElement('div');
  const layer = new TextLayer({
    textContentSource: page.streamTextContent(),
    container,
    viewport: page.getViewport({ scale: ACTUAL }),
  });
  holder.replaceChildren(container);
  container.className = 'pdf-text';
  layer.render().catch(() => undefined);
  return () => layer.cancel();
}

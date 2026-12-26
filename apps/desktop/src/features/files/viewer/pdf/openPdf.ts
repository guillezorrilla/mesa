import {
  GlobalWorkerOptions,
  getDocument,
  PasswordException,
  type PDFDocumentProxy,
} from 'pdfjs-dist/legacy/build/pdf.mjs';
import workerUrl from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?worker&url';
import { fromBase64 } from '@/lib/bridge/bytes';
import type { Size } from '../zoom/useZoom';
import { PdfAssets } from './pdfAssets';

// The legacy build, for the WebKit of a Mac that is not on the newest macOS.
GlobalWorkerOptions.workerSrc = workerUrl;

/** A PDF's points are 72 to the inch, and a screen's pixels 96. */
export const ACTUAL = 96 / 72;

export type OpenPdf = {
  document: PDFDocumentProxy;
  /** Of each page, so the scroll is as long before they are drawn as after. */
  sizes: Size[];
  /** As wide as the widest page. */
  size: Size;
};

/** Opens a PDF from its bytes in base64; `close` lets go of it and its worker. */
export function openPdf(bytes: string) {
  const task = getDocument({
    data: fromBase64(bytes),
    BinaryDataFactory: PdfAssets,
    useWorkerFetch: false,
    enableXfa: false,
    verbosity: 0,
  });
  const read = async (): Promise<OpenPdf> => {
    const document = await task.promise;
    const sizeOf = async (number: number): Promise<Size> => {
      const { width, height } = (await document.getPage(number)).getViewport({ scale: ACTUAL });
      return { width, height };
    };
    const first = await sizeOf(1);
    // A page that cannot be read keeps the place of one like the first.
    const sizes = await Promise.all(
      Array.from({ length: document.numPages }, (_, index) => sizeOf(index + 1).catch(() => first)),
    );
    const width = sizes.reduce((widest, size) => Math.max(widest, size.width), 0);
    return { document, sizes, size: { width, height: first.height } };
  };
  return { opened: read(), close: () => void task.destroy() };
}

export const whyNot = (error: unknown) =>
  error instanceof PasswordException
    ? 'This PDF asks for a password. Open it in your default app.'
    : `This PDF could not be read: ${error instanceof Error ? error.message : String(error)}`;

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

export type OpenPdf = { document: PDFDocumentProxy; size: Size };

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
    const { width, height } = (await document.getPage(1)).getViewport({ scale: ACTUAL });
    return { document, size: { width, height } };
  };
  return { opened: read(), close: () => void task.destroy() };
}

export const whyNot = (error: unknown) =>
  error instanceof PasswordException
    ? 'This PDF asks for a password. Open it in your default app.'
    : `This PDF could not be read: ${error instanceof Error ? error.message : String(error)}`;

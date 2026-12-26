// @vitest-environment happy-dom
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { fakeBridge, renderWithMesa } from '@/lib/testing';
import { openPdf } from './openPdf';
import { PdfPage } from './PdfPage';

vi.mock('pdfjs-dist/legacy/build/pdf.worker.min.mjs?worker&url', () => ({
  default: pathToFileURL(
    createRequire(import.meta.url).resolve('pdfjs-dist/legacy/build/pdf.worker.min.mjs'),
  ).href,
}));

/** A PDF of these objects, numbered from 1, the first its catalog. */
function pdfOf(objects: string[]) {
  let text = '%PDF-1.7\n';
  const offsets = objects.map((object, index) => {
    const at = text.length;
    text += `${index + 1} 0 obj${object}endobj\n`;
    return `${String(at).padStart(10, '0')} 00000 n \n`;
  });
  const table = text.length;
  return `${text}xref\n0 ${objects.length + 1}\n0000000000 65535 f \n${offsets.join('')}trailer<</Size ${objects.length + 1}/Root 1 0 R>>\nstartxref\n${table}\n%%EOF`;
}
const WORDS = 'BT /F1 28 Tf 72 700 Td (Press me) Tj ET';
const HOSTILE = pdfOf([
  '<</Type/Catalog/Pages 2 0 R/OpenAction<</S/JavaScript/JS(app.launchURL\\("https://example.com"\\))>>>>',
  '<</Type/Pages/Count 1/Kids[3 0 R]>>',
  '<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Resources<</Font<</F1 5 0 R>>>>/Contents 4 0 R/Annots[6 0 R 7 0 R]>>',
  `<</Length ${WORDS.length}>>stream\n${WORDS}\nendstream`,
  '<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>',
  '<</Type/Annot/Subtype/Link/Rect[72 690 400 730]/A<</S/URI/URI(https://example.com/pressed)>>>>',
  '<</Type/Annot/Subtype/Widget/FT/Tx/T(name)/Rect[72 200 200 220]/AA<</K<</S/JavaScript/JS(app.alert\\(1\\))>>>>>>',
]);

beforeEach(() => {
  // No canvas is painted here: only the words are measured.
  const canvas = document.createElement('canvas');
  const context = { canvas, measureText: () => ({ width: 1, fontBoundingBoxAscent: 1 }) };
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(context as never);
  // The font that comes with the app is not needed to read the words.
  vi.stubGlobal('fetch', () => Promise.resolve(new Response()));
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(private seen: (entries: { isIntersecting: boolean }[]) => void) {}
      observe = () => this.seen([{ isIntersecting: true }]);
      disconnect = () => undefined;
    },
  );
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test('the words of a page can be selected, and its links, fields and scripts are not there', async () => {
  const { opened, close } = openPdf(btoa(HOSTILE));
  const { document: pdf, size } = await opened;
  const page = await pdf.getPage(1);
  // The file does hold what is left out.
  expect((await page.getAnnotations()).map(({ subtype }) => subtype)).toEqual(['Link', 'Widget']);
  const { bridge, calls } = fakeBridge();
  await renderWithMesa(<PdfPage document={pdf} number={1} size={size} scale={1} />, bridge);
  await vi.waitFor(() =>
    expect(document.querySelector('.pdf-text span')?.textContent).toBe('Press me'),
  );
  const drawn = document.querySelector('[data-testid=pdf-page]');
  expect(drawn?.querySelectorAll('a, input, button, script, iframe, [href]')).toHaveLength(0);
  expect(drawn?.innerHTML).not.toContain('example.com');
  expect(calls).toEqual([]);
  await act(async () => close());
});

test('a file that is no PDF says so', async () => {
  const { opened } = openPdf(btoa('not a pdf'));
  await expect(opened).rejects.toThrow('Invalid PDF');
});

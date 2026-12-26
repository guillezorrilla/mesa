/**
 * What pdf.js needs for some files alone: the character maps of Chinese, Japanese and Korean text,
 * the fonts every reader is expected to have, and the decoders of two image formats. Each is a file
 * of the app, read when a PDF asks for it. The engine for a PDF's own scripts is not among them.
 */
const FILES = import.meta.glob<string>(
  [
    '../../../../../node_modules/pdfjs-dist/cmaps/*.bcmap',
    '../../../../../node_modules/pdfjs-dist/standard_fonts/*.{pfb,ttf}',
    '../../../../../node_modules/pdfjs-dist/wasm/{jbig2,openjpeg,qcms_bg}*',
  ],
  { query: '?url', import: 'default', eager: true },
);
const BY_NAME = new Map(Object.entries(FILES).map(([path, url]) => [path.split('/').pop(), url]));

/** Reads those files for pdf.js, and nothing else: a name that is not one of them fails. */
export class PdfAssets {
  async fetch({ filename }: { filename: string }) {
    const url = BY_NAME.get(filename);
    if (!url) throw new Error(`${filename} does not come with Mesa`);
    return new Uint8Array(await (await fetch(url)).arrayBuffer());
  }
}

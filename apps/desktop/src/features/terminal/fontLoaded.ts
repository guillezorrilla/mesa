/**
 * Waits for a terminal's font. xterm measures a font once, as it is given: one of the app's own that
 * is still loading would leave the rows at the height of another, and the last of them cut.
 */
export async function fontLoaded(size: number, family: string) {
  // One that does not load, or does not read as a font, is drawn as the browser falls back.
  await document.fonts?.load(`${size}px ${family}`).catch(() => undefined);
}

type Font = { fontSize: number; fontFamily: string };
export const sameFont = (a: Font, b: Font) =>
  a.fontSize === b.fontSize && a.fontFamily === b.fontFamily;

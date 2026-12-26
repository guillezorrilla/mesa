import type { FileTable } from '@mesa/core';

/** How tall every row is, in pixels: the rows not drawn are counted, not measured. */
export const ROW = 30;
/** The rows of one read. */
export const PAGE = 100;

/**
 * The first rows of the pages that show with the table scrolled to `top` in a view `height` tall, one
 * more on each side.
 * shortcut: a table is as tall as its rows, and a window draws up to 33 million pixels, so past about
 * a million rows the last ones are out of reach; scale the scroll when a file has them.
 */
export function pagesShown(top: number, height: number, matched: number) {
  const pageAt = (pixels: number) => Math.floor(pixels / (ROW * PAGE));
  const last = Math.max(0, Math.ceil(matched / PAGE) - 1);
  const first = Math.min(last, Math.max(0, pageAt(top) - 1));
  const end = Math.min(last, pageAt(top + height) + 1);
  return Array.from({ length: end - first + 1 }, (_, index) => (first + index) * PAGE + 1);
}

/** A column's width in characters: its longest cell, within what is still easy to read. */
export const widthOf = ({ width }: FileTable['columns'][number]) =>
  Math.min(48, Math.max(6, width)) + 4;

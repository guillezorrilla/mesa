import { drawnAs } from '../drawnAs';
import type { FileView } from './tab';

/** Whether a Markdown file is so long that drawing it would hold the window up. */
export const isLarge = (length: number) => length > 1_000_000;

/** The view a file of `length` opens in: drawn where it can be, Markdown as the setting says and a long one as its source. */
export function firstView(path: string, length: number, markdown: 'rendered' | 'source'): FileView {
  const drawn = drawnAs(path);
  if (drawn === 'markdown')
    return !isLarge(length) && markdown === 'rendered' ? 'rendered' : 'edit';
  return drawn ? 'rendered' : 'edit';
}

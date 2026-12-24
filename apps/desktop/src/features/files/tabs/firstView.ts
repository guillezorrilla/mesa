import { isMarkdown } from '../isMarkdown';
import type { FileView } from './tab';

/** Whether a Markdown file is so long that drawing it would hold the window up. */
export const isLarge = (length: number) => length > 1_000_000;

/** The view a file of `length` opens in: Markdown as the setting says, a long one as its source. */
export const firstView = (
  path: string,
  length: number,
  markdown: 'rendered' | 'source',
): FileView =>
  isMarkdown(path) && !isLarge(length) && markdown === 'rendered' ? 'rendered' : 'edit';

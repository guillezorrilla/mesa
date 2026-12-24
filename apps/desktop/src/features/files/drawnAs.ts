import { isMarkdown } from './isMarkdown';

/** How a text file is drawn. */
export type Drawn = 'markdown' | 'image' | 'table' | 'diagram' | 'notebook';

const KINDS: readonly (readonly [RegExp, Drawn])[] = [
  [/\.svg$/i, 'image'],
  [/\.[ct]sv$/i, 'table'],
  [/\.(mmd|mermaid)$/i, 'diagram'],
  [/\.ipynb$/i, 'notebook'],
];

/** How the text file at `path` is drawn; none for one that has only its source. */
export const drawnAs = (path: string): Drawn | undefined =>
  isMarkdown(path) ? 'markdown' : KINDS.find(([ending]) => ending.test(path))?.[1];

/** What the header calls each one drawn, beside its source. */
export const DRAWN_NAMES: Record<Drawn, string> = {
  markdown: 'Rendered',
  image: 'Image',
  table: 'Table',
  diagram: 'Diagram',
  notebook: 'Notebook',
};

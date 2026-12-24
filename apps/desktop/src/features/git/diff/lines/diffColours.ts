import type { DiffRow } from '@mesa/core';
import { languageOf, type Monaco } from '@/features/files/editor/monaco/loadMonaco';
import { inkOf } from '@/features/files/editor/monaco/theme';

/** A coloured stretch of a line, up to the next one. */
export type Ink = { from: number; color?: string; italic?: boolean };
/** Each side's coloured lines, by their number. */
export type DiffColours = { old: ReadonlyMap<number, Ink[]>; new: ReadonlyMap<number, Ink[]> };

/** The lines of one side, cut where the patch skips some, so each cut is read from its own start. */
function runsOf(rows: readonly DiffRow[], side: 'old' | 'new') {
  const runs: { first: number; text: string[] }[] = [];
  for (const row of rows) {
    const at = side === 'old' ? row.oldLine : row.newLine;
    if (row.kind === 'meta' || at === undefined) continue;
    const last = runs.at(-1);
    const text = side === 'old' ? row.left : row.right;
    if (last && last.first + last.text.length === at) last.text.push(text);
    else runs.push({ first: at, text: [text] });
  }
  return runs;
}

/** How long colouring may hold the window at a time, in milliseconds: half a frame. */
const SLICE = 8;

/**
 * Both sides of a file's diff in the editor's own colours, by the language of `path`.
 * shortcut: a hunk that starts inside a block comment or a long string reads as code until it
 * closes; colour from the whole file's text if that shows often.
 */
export async function diffColours(
  monaco: Monaco,
  path: string,
  rows: readonly DiffRow[],
): Promise<DiffColours> {
  const language = languageOf(monaco, path);
  // A language's rules load on first use, and tokenize gives none until they are there.
  await monaco.editor.colorize('', language, {});
  const { TokenizationRegistry } = await import('monaco-editor/editor/common/languages');
  const rules = TokenizationRegistry.get(language);
  let began = performance.now();
  const side = async (which: 'old' | 'new') => {
    const lines = new Map<number, Ink[]>();
    if (!rules) return lines;
    for (const run of runsOf(rows, which)) {
      let state = rules.getInitialState();
      for (const [i, text] of run.text.entries()) {
        // A long file is coloured in slices, so scrolling goes on meanwhile.
        if (performance.now() - began > SLICE) {
          await new Promise((next) => setTimeout(next));
          began = performance.now();
        }
        const { tokens, endState } = rules.tokenize(text, true, state);
        state = endState;
        lines.set(
          run.first + i,
          tokens.map(({ offset, type }) => ({ from: offset, ...inkOf(type) })),
        );
      }
    }
    return lines;
  };
  return { old: await side('old'), new: await side('new') };
}

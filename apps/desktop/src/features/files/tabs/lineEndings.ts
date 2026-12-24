import type { editor } from 'monaco-editor/editor';

const BREAK = /\r\n|\r|\n/g;

/**
 * How the lines of a text end: `main` the usual one, `each` only for a text the editor would
 * change by itself, one that mixes them (or uses a lone CR), with one entry per line break.
 */
export type LineEndings = { main: string; each?: string[] };

export function readEndings(text: string): LineEndings {
  const all = text.match(BREAK) ?? [];
  const counted = ['\n', '\r\n', '\r'].map((end) => ({
    end,
    count: all.filter((each) => each === end).length,
  }));
  const main = counted.reduce((best, next) => (next.count > best.count ? next : best)).end;
  return main === '\r' || all.some((end) => end !== main) ? { main, each: [...all] } : { main };
}

/** Follows an edit: lines that stay keep their ending, new ones get the usual one. */
export function followEdit(
  endings: LineEndings,
  // Ordered from the end of the text, so an earlier one never moves a later one's lines.
  changes: readonly Pick<editor.IModelContentChange, 'range' | 'text'>[],
) {
  if (!endings.each) return;
  for (const { range, text } of changes) {
    const added = (text.match(BREAK) ?? []).map(() => endings.main);
    endings.each.splice(
      range.startLineNumber - 1,
      range.endLineNumber - range.startLineNumber,
      ...added,
    );
  }
}

/** The model's text with each line ending as the file had it. */
export function textWithEndings(model: editor.ITextModel, endings: LineEndings) {
  const { each, main } = endings;
  // Not the model's own ending: the file may have another one since it was opened.
  if (!each) return model.getLinesContent().join(main);
  return model
    .getLinesContent()
    .map((line, index, lines) => (index < lines.length - 1 ? line + (each[index] ?? main) : line))
    .join('');
}

import type { editor } from 'monaco-editor/editor';

/** Whether `at` is between two characters: not inside a CRLF, nor a pair of surrogates. */
const whole = (text: string, at: number) => {
  const surrogate = (index: number, half: number) => (text.charCodeAt(index) & 0xfc00) === half;
  return !(
    (text[at - 1] === '\r' && text[at] === '\n') ||
    (surrogate(at - 1, 0xd800) && surrogate(at, 0xdc00))
  );
};

/** What differs between two texts: `from` to `to` in `before` becomes `text`. */
export function changedPart(before: string, after: string) {
  const most = Math.min(before.length, after.length);
  let from = 0;
  while (from < most && before[from] === after[from]) from++;
  while (from > 0 && !(whole(before, from) && whole(after, from))) from--;
  let same = 0;
  while (same < most - from && before[before.length - 1 - same] === after[after.length - 1 - same])
    same++;
  while (same > 0 && !(whole(before, before.length - same) && whole(after, after.length - same)))
    same--;
  return { from, to: before.length - same, text: after.slice(from, after.length - same) };
}

/** Puts `text` in `model` as one step to undo, changing only what differs: the cursor stays. */
export function replaceText(model: editor.ITextModel, text: string) {
  const next = text.replace(/\r\n|\r|\n/g, model.getEOL());
  const before = model.getValue();
  if (next === before) return;
  const part = changedPart(before, next);
  const start = model.getPositionAt(part.from);
  const end = model.getPositionAt(part.to);
  model.pushStackElement();
  model.pushEditOperations(
    [],
    [
      {
        range: {
          startLineNumber: start.lineNumber,
          startColumn: start.column,
          endLineNumber: end.lineNumber,
          endColumn: end.column,
        },
        text: part.text,
      },
    ],
    () => null,
  );
  model.pushStackElement();
}

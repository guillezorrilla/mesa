/** What a run of a cell left in the file. */
export type Output =
  | { kind: 'lines'; text: string }
  | { kind: 'image'; type: string; bytes: string }
  | { kind: 'svg' | 'html' | 'markdown'; text: string; plain: string };
export type Cell =
  | { kind: 'markdown'; text: string }
  | { kind: 'raw'; text: string }
  | { kind: 'code'; text: string; count?: number; outputs: Output[] };
export type Notebook = { language: string; cells: Cell[] };

type Json = { [key: string]: unknown };
const isObject = (value: unknown): value is Json =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
const objects = (value: unknown) => (Array.isArray(value) ? value.filter(isObject) : []);
const at = (value: unknown, key: string) => (isObject(value) ? value[key] : undefined);
/** A text is saved whole or as its lines. */
const textIn = (value: unknown): string =>
  Array.isArray(value)
    ? value.filter((line) => typeof line === 'string').join('')
    : typeof value === 'string'
      ? value
      : '';

const IMAGES = ['png', 'jpeg', 'gif', 'webp'] as const;
/** Base64 as `atob` takes it, else nothing. */
const base64In = (value: unknown) => {
  const bytes = textIn(value).replace(/\s/g, '');
  return /^[A-Za-z0-9+/]+={0,2}$/.test(bytes) && bytes.length % 4 === 0 ? bytes : '';
};

/** The richest form of a result that is shown. Format 4 names them by type, format 3 by a word. */
function richest(data: unknown): Output {
  for (const name of IMAGES) {
    const type = `image/${name}`;
    const bytes = base64In(at(data, type) ?? at(data, name));
    if (bytes) return { kind: 'image', type, bytes };
  }
  const plain = textIn(at(data, 'text/plain') ?? at(data, 'text'));
  const rich = [
    ['svg', 'image/svg+xml'],
    ['html', 'text/html'],
    ['markdown', 'text/markdown'],
  ] as const;
  for (const [kind, type] of rich) {
    const text = textIn(at(data, type) ?? at(data, kind));
    if (text) return { kind, text, plain };
  }
  return { kind: 'lines', text: plain };
}

function outputIn(output: Json): Output {
  switch (output.output_type) {
    case 'stream':
      return { kind: 'lines', text: textIn(output.text) };
    case 'error':
    case 'pyerr': {
      const trace = traceIn(output.traceback);
      return { kind: 'lines', text: trace || `${output.ename}: ${output.evalue}` };
    }
    default:
      return richest(output.data ?? output);
  }
}
const traceIn = (value: unknown) =>
  Array.isArray(value) ? value.filter((line) => typeof line === 'string').join('\n') : '';

function cellIn(cell: Json): Cell {
  const text = textIn(cell.source ?? cell.input);
  switch (cell.cell_type) {
    case 'markdown':
      return { kind: 'markdown', text };
    case 'heading': {
      const level = Math.min(6, Math.max(1, Number(cell.level) || 1));
      return { kind: 'markdown', text: `${'#'.repeat(level)} ${text}` };
    }
    case 'code': {
      const count = cell.execution_count ?? cell.prompt_number;
      return {
        kind: 'code',
        text,
        count: typeof count === 'number' ? count : undefined,
        outputs: objects(cell.outputs).map(outputIn),
      };
    }
    default:
      return { kind: 'raw', text };
  }
}

/** The cells of a notebook (nbformat 3 or 4); throws when `text` is none. */
export function readNotebook(text: string): Notebook {
  const file: unknown = JSON.parse(text);
  const sheets = [file, ...objects(at(file, 'worksheets'))];
  if (!sheets.some((sheet) => Array.isArray(at(sheet, 'cells'))))
    throw new Error('it has no cells');
  const about = at(file, 'metadata');
  const cells = sheets.flatMap((sheet) => objects(at(sheet, 'cells')));
  const language =
    at(at(about, 'language_info'), 'name') ??
    at(at(about, 'kernelspec'), 'language') ??
    cells.find((cell) => cell.language)?.language;
  return {
    language: typeof language === 'string' ? language.toLowerCase() : 'python',
    cells: cells.map(cellIn),
  };
}

import type { Monaco } from './loadMonaco';

/** The editor's theme names, defined from the interface's own tokens (style.css). */
const NAMES = { dark: 'mesa-dark', light: 'mesa-light' };

/** Each colour of the code and the token of the interface it is drawn with. */
const CODE: readonly (readonly [scope: string, token: string, style?: string])[] = [
  ['comment', '--muted-foreground', 'italic'],
  ['keyword', '--tracker-linear'],
  ['string', '--state-idle'],
  ['regexp', '--state-idle'],
  ['number', '--state-waiting'],
  ['constant', '--state-waiting'],
  ['type', '--state-working'],
  ['tag', '--state-working'],
  ['key', '--state-working'],
  ['string.key.json', '--state-working'],
  ['string.value.json', '--state-idle'],
  ['attribute.name', '--state-waiting'],
  ['attribute.value', '--state-idle'],
  ['annotation', '--tracker-clickup'],
  ['metatag', '--tracker-clickup'],
];

/** How a token is drawn outside the editor, by the same table: the longest scope it starts with. */
export function inkOf(type: string): { color: string; italic: boolean } | undefined {
  let best: (typeof CODE)[number] | undefined;
  for (const rule of CODE)
    if (
      (type === rule[0] || type.startsWith(`${rule[0]}.`)) &&
      rule[0].length > (best?.[0].length ?? 0)
    )
      best = rule;
  return best && { color: `var(${best[1]})`, italic: best[2] === 'italic' };
}

/** A CSS colour as the #rrggbb the editor takes, by drawing one pixel of it. */
function hex(color: string, fallback: string) {
  const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  // No canvas where a test runs.
  if (!canvas || !color) return fallback;
  canvas.fillStyle = color;
  canvas.fillRect(0, 0, 1, 1);
  const [r = 0, g = 0, b = 0] = canvas.getImageData(0, 0, 1, 1).data;
  return `#${[r, g, b].map((part) => part.toString(16).padStart(2, '0')).join('')}`;
}

/** Draws every editor with the interface's colours as they are now. */
export function applyTheme(monaco: Monaco, dark: boolean) {
  const style = getComputedStyle(document.documentElement);
  const ink = dark ? '#eeeeee' : '#222222';
  const token = (name: string, fallback = ink) =>
    hex(style.getPropertyValue(name).trim(), fallback);
  const paper = dark ? '#000000' : '#ffffff';
  const name = dark ? NAMES.dark : NAMES.light;
  const accent = token('--state-working');
  const [added, removed] = [token('--state-idle'), token('--state-failed')];
  monaco.editor.defineTheme(name, {
    base: dark ? 'vs-dark' : 'vs',
    inherit: true,
    rules: CODE.map(([scope, from, fontStyle]) => ({
      token: scope,
      foreground: token(from).slice(1),
      ...(fontStyle ? { fontStyle } : {}),
    })),
    colors: {
      'editor.background': token('--background', paper),
      'editor.foreground': token('--foreground'),
      'editor.lineHighlightBackground': token('--accent', paper),
      'editor.lineHighlightBorder': '#00000000',
      'editorLineNumber.foreground': token('--muted-foreground'),
      'editorLineNumber.activeForeground': token('--foreground'),
      'editorCursor.foreground': token('--foreground'),
      'editor.selectionBackground': `${accent}55`,
      'editor.inactiveSelectionBackground': `${accent}33`,
      'editorIndentGuide.background1': token('--border'),
      'editorIndentGuide.activeBackground1': token('--muted-foreground'),
      'editorWidget.background': token('--popover', paper),
      'editorWidget.foreground': token('--popover-foreground'),
      'editorWidget.border': token('--border'),
      'editorHoverWidget.background': token('--popover', paper),
      'editorHoverWidget.border': token('--border'),
      'input.background': token('--background', paper),
      'input.foreground': token('--foreground'),
      'input.border': token('--input'),
      focusBorder: token('--ring'),
      'list.activeSelectionBackground': token('--accent', paper),
      'list.activeSelectionForeground': token('--foreground'),
      'list.hoverBackground': token('--accent', paper),
      // As All changes tints its rows, under their numbers too: a line added or removed whole has the
      // line's tint and the text's, and its numbers the sum of the two.
      'diffEditor.insertedLineBackground': `${added}14`,
      'diffEditorGutter.insertedLineBackground': `${added}2c`,
      'diffEditor.insertedTextBackground': `${added}1a`,
      'diffEditor.removedLineBackground': `${removed}14`,
      'diffEditorGutter.removedLineBackground': `${removed}2c`,
      'diffEditor.removedTextBackground': `${removed}1a`,
      'scrollbar.shadow': '#00000000',
    },
  });
  monaco.editor.setTheme(name);
}

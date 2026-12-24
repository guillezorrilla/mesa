/** The properties at the very top of a Markdown file, between two lines of dashes. */
const BLOCK = /^---[ \t]*\r?\n(?=[\w"'][^\n]*:)([\s\S]*?\n)---[ \t]*(?:\r?\n|$)/;
const KEY = /^(["']?)([\w][^:]*?)\1:(?:[ \t]+(.*))?$/;

const unquoted = (text: string) => text.trim().replace(/^(["'])(.*)\1$/, '$2');

/**
 * What a text's front matter holds, a row for each key at its top level, and the text with it blanked:
 * as long as before, so a place in one is the same place in the other.
 */
export function readFrontMatter(text: string) {
  const [block, inner = ''] = BLOCK.exec(text) ?? [];
  if (!block) return { rows: [], body: text };
  const rows: { key: string; value: string }[] = [];
  for (const line of inner.split(/\r?\n/)) {
    const [, , key, value = ''] = KEY.exec(line) ?? [];
    const last = rows.at(-1);
    if (key) rows.push({ key, value: unquoted(value) });
    else if (last && line.trim()) {
      // An item of its list, or more of its value as written.
      const [, item] = /^\s*-\s+(.*)$/.exec(line) ?? [];
      const more = item === undefined ? line.trim() : unquoted(item);
      last.value = [last.value, more].filter(Boolean).join(item === undefined ? ' ' : ', ');
    }
  }
  return { rows, body: block.replace(/[^\n]/g, ' ') + text.slice(block.length) };
}

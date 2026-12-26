import type { ColourCode, ColouredLine } from '@/components/text/markdown/codeColours';
import { loadMonaco, type Monaco } from './loadMonaco';
import { applyTheme } from './theme';

/** shortcut: a longer block stays plain, as it is coloured in one go; colour it by its lines on screen when one is missed. */
const MOST = 200_000;

/** The language a fence names, by its id, another name of it, or a file ending. */
const languageOf = (monaco: Monaco, name: string) => {
  const named = name.toLowerCase();
  return monaco.languages
    .getLanguages()
    .find(
      ({ id, aliases, extensions }) =>
        id === named ||
        aliases?.some((alias) => alias.toLowerCase() === named) ||
        extensions?.includes(`.${named}`),
    )?.id;
};

/** The colours of `html`, what the editor made of `line`, on the line itself. */
function piecesOf(line: string, html: string): ColouredLine {
  let at = 0;
  const pieces = [
    ...new DOMParser().parseFromString(html, 'text/html').querySelectorAll('span[class]'),
  ].map(({ className, textContent }) => {
    const from = at;
    at += textContent?.length ?? 0;
    return { text: line.slice(from, at), className };
  });
  return at === line.length ? pieces : [{ text: line }];
}

/** Colours code with the editor's own highlighter and theme, which load with the first block. */
export function colourWith(dark: boolean): ColourCode {
  let themed: Promise<Monaco> | undefined;
  return async (code, language) => {
    if (code.length > MOST) return undefined;
    themed ??= loadMonaco().then((monaco) => {
      applyTheme(monaco, dark);
      return monaco;
    });
    const monaco = await themed;
    const id = languageOf(monaco, language);
    if (!id || id === 'plaintext') return undefined;
    const lines = code.split(/\r?\n/);
    // One character stays one: a tab would come back as several.
    const html = await monaco.editor.colorize(lines.join('\n').replaceAll('\t', ' '), id, {});
    const coloured = html.split('<br/>');
    return lines.map((line, index) => piecesOf(line, coloured[index] ?? ''));
  };
}

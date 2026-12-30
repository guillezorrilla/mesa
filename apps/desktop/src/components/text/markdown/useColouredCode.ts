import { type RefObject, use, useEffect, useState } from 'react';
import { useNear } from '@/lib/window/useNear';
import { CodeColoursContext, type ColouredLine } from './codeColours';

type Coloured = { code: string; lines: readonly ColouredLine[] };

/** `code` in the colours of the lines an edit left alone, so typing does not blink all of it plain. */
function recoloured({ code: before, lines }: Coloured, code: string): readonly ColouredLine[] {
  const was = before.split(/\r?\n/);
  const now = code.split(/\r?\n/);
  const least = Math.min(was.length, now.length);
  let top = 0;
  while (top < least && was[top] === now[top]) top++;
  let end = 0;
  while (end < least - top && was.at(-1 - end) === now.at(-1 - end)) end++;
  return now.map((text, i) => {
    const same = i < top ? i : i < now.length - end ? -1 : i + was.length - now.length;
    return lines[same] ?? [{ text }];
  });
}

/** The lines of `code` in the editor's colours, once `block` has been on the screen; none until then. */
export function useColouredCode(
  block: RefObject<HTMLElement | null>,
  code: string,
  language: string | undefined,
) {
  const colour = use(CodeColoursContext);
  const seen = useNear(block, 200);
  const [coloured, setColoured] = useState<Coloured>();
  useEffect(() => {
    if (!seen || !language || !colour) return;
    let shown = true;
    // Code that cannot be coloured stays plain, which it already is.
    colour(code, language).then(
      (lines) => shown && setColoured(lines && { code, lines }),
      () => {},
    );
    return () => {
      shown = false;
    };
  }, [seen, language, colour, code]);
  if (!coloured || !language) return undefined;
  return coloured.code === code ? coloured.lines : recoloured(coloured, code);
}

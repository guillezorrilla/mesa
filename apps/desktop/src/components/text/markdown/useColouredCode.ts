import { type RefObject, use, useEffect, useState } from 'react';
import { CodeColoursContext, type ColouredLine } from './codeColours';
import { useSeen } from './useSeen';

/** The lines of `code` in the editor's colours, once `block` has been on the screen; none until then. */
export function useColouredCode(
  block: RefObject<HTMLElement | null>,
  code: string,
  language: string | undefined,
) {
  const colour = use(CodeColoursContext);
  const seen = useSeen(block);
  const [coloured, setColoured] = useState<{ code: string; lines: readonly ColouredLine[] }>();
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
  return coloured?.code === code ? coloured.lines : undefined;
}

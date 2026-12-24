import { type RefObject, use, useEffect, useState } from 'react';
import { useNear } from '@/lib/window/useNear';
import { CodeColoursContext, type ColouredLine } from './codeColours';

/** The lines of `code` in the editor's colours, once `block` has been on the screen; none until then. */
export function useColouredCode(
  block: RefObject<HTMLElement | null>,
  code: string,
  language: string | undefined,
) {
  const colour = use(CodeColoursContext);
  const seen = useNear(block, 200);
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

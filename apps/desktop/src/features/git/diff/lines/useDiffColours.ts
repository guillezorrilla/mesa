import type { DiffRow } from '@mesa/core';
import { useEffect, useState } from 'react';
import { loadMonaco } from '@/features/files/editor/monaco/loadMonaco';
import { type DiffColours, diffColours } from './diffColours';

/** A file past this many lines shows without colours, and says so. */
const MOST_LINES = 20_000;

/** Whether a file's diff reaches past the lines that are coloured. */
export const tooLong = (rows: readonly DiffRow[]) => {
  const last = rows.at(-1);
  return Math.max(rows.length, last?.oldLine ?? 0, last?.newLine ?? 0) > MOST_LINES;
};

/** One file's lines coloured by its language, once `near` (on screen, or close); none until then. */
export function useDiffColours(path: string | undefined, rows: DiffRow[], near: boolean) {
  const [coloured, setColoured] = useState<{ rows: DiffRow[]; colours: DiffColours }>();
  const wanted = near && path !== undefined && !tooLong(rows);
  useEffect(() => {
    if (!wanted) return;
    let live = true;
    loadMonaco()
      .then((monaco) => diffColours(monaco, path, rows))
      .then(
        (colours) => live && setColoured({ rows, colours }),
        // Without its colours a diff still says everything.
        () => undefined,
      );
    return () => {
      live = false;
    };
  }, [wanted, path, rows]);
  return coloured?.rows === rows ? coloured.colours : undefined;
}

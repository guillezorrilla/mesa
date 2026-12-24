import type { DiffRow } from '@mesa/core';
import { useResetState } from '@/lib/useResetState';
import type { DiffFile } from '../diffFiles';

/** Reads a file's diff with every unchanged line. */
export type ReadWhole = (file: DiffFile) => Promise<DiffRow[] | undefined>;

/** A file's lines: those of the patch, then the whole file's once lines the patch left out are asked for. */
export function useWholeFile(file: DiffFile, readWhole: ReadWhole | undefined) {
  const [whole, setWhole] = useResetState<DiffRow[] | undefined>(undefined, file.rows);
  return {
    rows: whole ?? file.rows,
    onWhole:
      readWhole && !whole
        ? () => void readWhole(file).then((rows) => rows && setWhole(rows))
        : undefined,
  };
}

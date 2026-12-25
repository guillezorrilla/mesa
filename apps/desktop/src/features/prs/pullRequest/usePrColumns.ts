import type { RefObject } from 'react';
import { useState } from 'react';
import { useKept } from '@/lib/keptValue';
import { useElementWidth } from '@/lib/window/useElementSize';

/** From this many pixels the three columns fit beside each other. */
const THREE = 960;

/**
 * Which columns show beside the diff, kept as last asked. Where `row` has no room for three, the
 * one at the right is closed until asked for, and laid over the diff.
 */
export function usePrColumns(row: RefObject<HTMLElement | null>) {
  const three = useElementWidth(row, 1200) >= THREE;
  const [files, keepFiles] = useKept('mesa.pr.files');
  const [side, keepSide] = useKept('mesa.pr.side');
  const [over, setOver] = useState(false);
  const hidden = (shown: boolean) => (shown ? undefined : 'hidden');
  return {
    files: files !== 'hidden',
    showFiles: (shown: boolean) => keepFiles(hidden(shown)),
    side: three ? side !== 'hidden' : over,
    sideOver: !three,
    showSide: (shown: boolean) => (three ? keepSide(hidden(shown)) : setOver(shown)),
  };
}

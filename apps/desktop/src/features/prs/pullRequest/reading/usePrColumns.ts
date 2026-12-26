import type { RefObject } from 'react';
import { useState } from 'react';
import { useKept } from '@/lib/keptValue';
import { useElementWidth } from '@/lib/window/useElementSize';

/** From this many pixels the three columns fit beside each other. */
const THREE = 960;

/**
 * Which columns show beside the diff, kept as last asked. Where `row` has no room for three, the
 * one at the right is closed until asked for, and laid over the diff. `asked`: it is from the start.
 */
export function usePrColumns(row: RefObject<HTMLElement | null>, asked: boolean) {
  const three = useElementWidth(row, 1200) >= THREE;
  const [files, keepFiles] = useKept('mesa.pr.files');
  const [side, keepSide] = useKept('mesa.pr.side');
  const [open, setOpen] = useState(asked);
  const hidden = (shown: boolean) => (shown ? undefined : 'hidden');
  return {
    files: files !== 'hidden',
    showFiles: (shown: boolean) => keepFiles(hidden(shown)),
    side: open || (three && side !== 'hidden'),
    sideOver: !three,
    showSide: (shown: boolean) => {
      setOpen(shown && !three);
      if (three) keepSide(hidden(shown));
    },
  };
}

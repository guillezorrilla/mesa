import type { RefObject } from 'react';
import { useState } from 'react';
import { useKept } from '@/lib/keptValue';
import { useElementWidth } from '@/lib/window/useElementSize';
import type { SideTab } from '../side/SideColumn';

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
  const [tab, setTab] = useState<SideTab>(asked ? 'checks' : 'comments');
  // The same review can be kept while another screen asks to open Checks again.
  const [wasAsked, setWasAsked] = useState(asked);
  if (asked !== wasAsked) {
    setWasAsked(asked);
    if (asked) {
      setOpen(true);
      setTab('checks');
    }
  }
  const hidden = (shown: boolean) => (shown ? undefined : 'hidden');
  return {
    tab,
    setTab,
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

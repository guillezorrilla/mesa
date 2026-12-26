import { useState } from 'react';
import type { PaletteMode } from '@/features/search/CommandPalette';

/**
 * The command palette's mode while open (undefined when closed), and the element focus returns to
 * when it closes: the one focused before it opened, kept when it changes mode.
 */
export function useSearchPalette() {
  const [mode, setMode] = useState<PaletteMode>();
  const [returnFocus, setReturnFocus] = useState<HTMLElement | null>(null);
  const openSearch = (next: PaletteMode = 'all') => {
    if (!mode) setReturnFocus(document.activeElement as HTMLElement | null);
    setMode(next);
  };
  const closeSearch = () => setMode(undefined);
  /** The shortcut for `next`: opens the palette in that mode, or closes it if already there. */
  const toggleSearch = (next: PaletteMode) => (mode === next ? closeSearch() : openSearch(next));
  return { mode, returnFocus, openSearch, closeSearch, toggleSearch };
}

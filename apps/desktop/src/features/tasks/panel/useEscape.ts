import { useEffect } from 'react';

/** Calls `onEscape` for an Escape that nothing else used: no menu or dialog, no search to empty. */
export function useEscape(active: boolean, onEscape: () => void) {
  useEffect(() => {
    if (!active) return;
    const pressed = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || event.isComposing) return;
      const at = event.target;
      if (at instanceof HTMLInputElement && at.type === 'search' && at.value) return;
      onEscape();
    };
    window.addEventListener('keydown', pressed);
    return () => window.removeEventListener('keydown', pressed);
  }, [active, onEscape]);
}

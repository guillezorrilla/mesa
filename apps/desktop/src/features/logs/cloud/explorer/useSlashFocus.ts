import { useEffect, useRef } from 'react';

/** The slash shortcut goes to the query editor when open, otherwise to search. */
export function useSlashFocus<T extends HTMLInputElement | HTMLTextAreaElement>(enabled = true) {
  const box = useRef<T>(null);
  useEffect(() => {
    if (!enabled) return;
    const focus = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (
        event.key !== '/' ||
        target?.closest('input, textarea, [contenteditable="true"], [role="dialog"]')
      )
        return;
      event.preventDefault();
      box.current?.focus();
    };
    window.addEventListener('keydown', focus);
    return () => window.removeEventListener('keydown', focus);
  }, [enabled]);
  return box;
}

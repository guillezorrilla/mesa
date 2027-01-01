import { useEffect, useEffectEvent } from 'react';

/** While `on`, Escape anywhere in the window does this alone, before whatever else it would end. */
export function useEscape(on: boolean, onEscape: () => void) {
  const escape = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== 'Escape' || event.isComposing) return;
    event.preventDefault();
    event.stopPropagation();
    onEscape();
  });
  useEffect(() => {
    if (!on) return;
    const hear = (event: KeyboardEvent) => escape(event);
    window.addEventListener('keydown', hear, true);
    return () => window.removeEventListener('keydown', hear, true);
  }, [on]);
}

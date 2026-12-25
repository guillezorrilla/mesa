import { useEffect, useEffectEvent } from 'react';
import { typing } from '@/lib/keyboard/typing';
import { useModalOpen } from '@/lib/window/useModalOpen';

/** Runs `keys` (each by its lower case letter) while nothing is typed or open over the screen. */
export function useReviewKeys(keys: Readonly<Record<string, () => void>>) {
  const modal = useModalOpen();
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (modal || event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return;
    const act = typing(event.target) ? undefined : keys[event.key.toLowerCase()];
    if (!act) return;
    event.preventDefault();
    act();
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => onKey(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);
}

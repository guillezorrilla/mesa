import { useEffect, useEffectEvent } from 'react';
import { pressed } from './shortcutKeys';

export type ShortcutKeys = readonly (readonly [shortcut: string, run: () => void])[];

/** Runs a screen's own shortcuts wherever the keyboard is: the first of `keys` that a press matches. */
export function useShortcutKeys(keys: ShortcutKeys) {
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    // Command only: a terminal's own Ctrl+J is a new line.
    if (event.repeat || !event.metaKey) return;
    const key = keys.find(([shortcut]) => pressed(event, shortcut));
    if (!key) return;
    event.preventDefault();
    key[1]();
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => onKey(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);
}

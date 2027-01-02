type Modifiers = Pick<KeyboardEvent, 'metaKey' | 'ctrlKey' | 'shiftKey' | 'altKey'>;

/** Whether the modifiers held are exactly those of `shortcut`: Mod is Command or Control. */
export function holds(event: Modifiers, shortcut: string) {
  const parts = shortcut.split('+');
  return (
    (event.metaKey || event.ctrlKey) === parts.includes('Mod') &&
    event.shiftKey === parts.includes('Shift') &&
    event.altKey === parts.includes('Alt')
  );
}

/** Whether a key event is exactly `shortcut`, with the same modifiers. */
export const pressed = (event: Modifiers & Pick<KeyboardEvent, 'key'>, shortcut: string) =>
  holds(event, shortcut) && event.key.toLowerCase() === shortcut.split('+').at(-1)?.toLowerCase();

const CAPS: Record<string, string> = {
  Mod: '⌘',
  Shift: '⇧',
  Alt: '⌥',
  Ctrl: '⌃',
  ArrowUp: '↑',
  ArrowDown: '↓',
};

/** "Mod+Shift+F" as the key caps a Mac shows: ⌘ ⇧ F. */
export const keyCaps = (shortcut: string) =>
  shortcut.split('+').map((part) => CAPS[part] ?? part.toUpperCase());

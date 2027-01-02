/** Profile-scoped app shortcuts. Mod is Command on macOS and Control elsewhere. */
export const DEFAULT_SHORTCUTS = {
  search: 'Mod+K',
  board: 'Mod+1',
  newSession: 'Mod+N',
  switchSession: 'Mod+Shift+K',
  toggleUnread: 'Mod+Shift+U',
  goToBot: 'Mod+Alt+1',
  nextBot: 'Mod+Alt+J',
  previousBot: 'Mod+Alt+K',
} as const;

export type ShortcutAction = keyof typeof DEFAULT_SHORTCUTS;
export type Shortcuts = Record<ShortcutAction, string>;

/** The one shortcut that is nine: its modifiers with each of 1 to 9, kept as the one with 1. */
const isNine = (action: string) => action === 'goToBot';

/** Every key that `binding` of `action` takes. */
export const boundKeys = (action: string, binding: string): string[] =>
  !binding
    ? []
    : isNine(action)
      ? Array.from({ length: 9 }, (_, n) => binding.replace(/1$/, String(n + 1)))
      : [binding];

/** What `action` keeps for the combination `pressed`; none when it takes another kind. */
export const bindingFor = (action: ShortcutAction, pressed: string) => {
  if (!isNine(action)) return pressed;
  return /[1-9]$/.test(pressed) ? pressed.replace(/.$/, '1') : undefined;
};

/**
 * Shortcuts Mesa fixes rather than the profile: the Keyboard Shortcuts dialog and the command
 * palette show them, and the screen that acts on each checks it.
 */
export const FIXED_SHORTCUTS = {
  keyboardShortcuts: 'Mod+/',
  goToFile: 'Mod+P',
  // In Quick Open: where the setting does not open files, Mesa or the person's own editor.
  openOther: 'Mod+Shift+Enter',
  filterFiles: 'Mod+F',
  findItem: 'Mod+F',
  // In an open item, through the list it was opened from.
  previousItem: 'Mod+Alt+ArrowUp',
  nextItem: 'Mod+Alt+ArrowDown',
  // With the keyboard in a terminal, where the tree's filter is not.
  findInTerminal: 'Mod+F',
  findInFiles: 'Mod+Shift+F',
  startSession: 'Mod+Enter',
  sendFeedback: 'Mod+Enter',
  // orca's chat toggle key (terminal.toggleNativeChat).
  toggleChat: 'Mod+Shift+J',
  // The keyboard across between a session and its side pane, and the pane over the whole session
  // area and back (CONTEXT.md, Side pane); each panel's own key is in the app's list of them.
  focusPane: 'Mod+J',
  fullPane: 'Mod+Shift+M',
  // In the File area (CONTEXT.md).
  saveFile: 'Mod+S',
  closeTab: 'Mod+W',
  previousTab: 'Ctrl+Tab',
  // In API Studio, whose tabs save and close with the two keys above.
  newRequest: 'Mod+T',
  wrapLines: 'Alt+Z',
  nextView: 'Mod+Shift+V',
  findInText: 'Mod+F',
  zoomIn: 'Mod+=',
  zoomOut: 'Mod+-',
  zoomFit: 'Mod+0',
} as const;

const RESERVED = new Set(['Mod+Q', 'Mod+W', 'Mod+R', 'Mod+H', 'Mod+M']);

/** Canonical, simple combinations that do not take common window/browser controls. */
export const validShortcut = (value: string): boolean =>
  /^Mod\+(?:Shift\+)?(?:Alt\+)?[A-Z0-9]$/.test(value) && !RESERVED.has(value);

export function shortcutFromKeys(keys: {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  code?: string;
}): string | undefined {
  if (!keys.metaKey && !keys.ctrlKey) return undefined;
  let key = keys.key.toUpperCase();
  // Option and Shift type another character, such as ¡ for 1: the key pressed is its code's.
  if (!/^[A-Z0-9]$/.test(key) && (keys.altKey || keys.shiftKey))
    key = /^(?:Key|Digit)([A-Z0-9])$/.exec(keys.code ?? '')?.[1] ?? '';
  if (!/^[A-Z0-9]$/.test(key)) return undefined;
  const value = `Mod+${keys.shiftKey ? 'Shift+' : ''}${keys.altKey ? 'Alt+' : ''}${key}`;
  return validShortcut(value) ? value : undefined;
}

/** A shortcut's value: a valid combination, or '' for one left unbound (unbindTakenDefaults). */
export const validBinding = (action: string, value: string) =>
  value === '' || (validShortcut(value) && (!isNine(action) || value.endsWith('+1')));

/** Whether no two of `shortcuts` take the same key. */
export const uniqueShortcuts = (shortcuts: Record<string, string>) => {
  const keys = Object.entries(shortcuts).flatMap(([action, key]) => boundKeys(action, key));
  return new Set(keys).size === keys.length;
};

/**
 * Actions added after profiles could bind their default key to another action. Such a profile
 * keeps its binding: the newer action, absent from it, is unbound ('') until a person sets it.
 * Any other clash is a person's own and is refused.
 */
const ADDED_LATER: readonly ShortcutAction[] = [
  'toggleUnread',
  'goToBot',
  'nextBot',
  'previousBot',
];

/** Leaves each ADDED_LATER action unbound in `input` when another action holds its default key. */
export function unbindTakenDefaults(input: unknown) {
  if (!input || typeof input !== 'object') return input;
  const taken = new Set(
    Object.entries(input).flatMap(([action, key]) => boundKeys(action, String(key))),
  );
  const unbound = ADDED_LATER.filter(
    (action) =>
      !(action in input) &&
      boundKeys(action, DEFAULT_SHORTCUTS[action]).some((key) => taken.has(key)),
  ).map((action) => [action, '']);
  return unbound.length ? { ...input, ...Object.fromEntries(unbound) } : input;
}

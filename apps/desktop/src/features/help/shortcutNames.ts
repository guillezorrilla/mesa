import type { Shortcuts } from '@mesa/core';
import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { SIDE_PANELS } from '../sessions/pane/sidePanels';

/** The profile's shortcuts, each customizable, global ones in this order: one label per key. */
const LABELS: Record<keyof Shortcuts, string> = {
  search: 'Command palette',
  switchSession: 'Switch session',
  newSession: 'New session',
  board: 'Go to Sessions',
  toggleUnread: 'Mark session unread or read',
  goToBot: 'Go to bot 1 to 9',
  nextBot: 'Next bot',
  previousBot: 'Previous bot',
};
export const CUSTOM = Object.entries(LABELS).map(([key, label]) => ({
  key: key as keyof Shortcuts,
  label,
}));
export const PROJECT = [
  ['Go to file', FIXED_SHORTCUTS.goToFile],
  ['Filter the file tree', FIXED_SHORTCUTS.filterFiles],
  ["Find an item in a bot's panel", FIXED_SHORTCUTS.findItem],
  ["Previous item in a bot's list", FIXED_SHORTCUTS.previousItem],
  ["Next item in a bot's list", FIXED_SHORTCUTS.nextItem],
  ['Find in files', FIXED_SHORTCUTS.findInFiles],
  ['Start session from the goal box', FIXED_SHORTCUTS.startSession],
] as const;
export const FILE_AREA = [
  ['Save the file or API request', FIXED_SHORTCUTS.saveFile],
  ['New API request', FIXED_SHORTCUTS.newRequest],
  ['Close the tab', FIXED_SHORTCUTS.closeTab],
  ['Go to the tab shown before', FIXED_SHORTCUTS.previousTab],
  ['Wrap long lines, or not', FIXED_SHORTCUTS.wrapLines],
  ['Show a file drawn, its source or its changes', FIXED_SHORTCUTS.nextView],
  ['Find in the text', FIXED_SHORTCUTS.findInText],
  ['Zoom in on an image, a PDF or a diagram', FIXED_SHORTCUTS.zoomIn],
  ['Zoom out', FIXED_SHORTCUTS.zoomOut],
  ['Fit it again', FIXED_SHORTCUTS.zoomFit],
] as const;
export const SIDE_PANE: (readonly [string, string])[] = [
  ...SIDE_PANELS.map(({ label, shortcut }) => [`Open ${label}`, shortcut] as const),
  ['Move between the session and the pane', FIXED_SHORTCUTS.focusPane],
  ['Full width, and back', FIXED_SHORTCUTS.fullPane],
];
/** Every fixed shortcut by its name, so a customized one cannot take it. */
export const FIXED: (readonly [string, string])[] = [
  ['Keyboard shortcuts', FIXED_SHORTCUTS.keyboardShortcuts],
  ['Send feedback', FIXED_SHORTCUTS.sendFeedback],
  ['Switch session between Terminal and Chat', FIXED_SHORTCUTS.toggleChat],
  ['Find in the terminal', FIXED_SHORTCUTS.findInTerminal],
  ...PROJECT,
  ...FILE_AREA,
  ...SIDE_PANE,
];

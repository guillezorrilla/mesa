import type { KeyboardEvent } from 'react';
import { focusPanelBody } from '@/lib/keyboard/focusPanelBody';

/** Puts the keyboard in what `session` shows: its chat's composer, else its terminal. */
export function focusSession(session: HTMLElement | null) {
  const fields = session?.querySelectorAll<HTMLElement>(
    '[data-session-input], .xterm-helper-textarea',
  );
  [...(fields ?? [])].find((field) => field.checkVisibility())?.focus();
}

/** Puts the keyboard in what `part` of the pane shows, unless it is there already. */
export function focusPane(pane: HTMLElement | null, part?: 'area' | 'column') {
  focusPanelBody(part ? pane?.querySelector(`[data-part="${part}"]`) : pane);
}

// Escape anywhere in the pane goes back to the session, unless something in it used the key.
export function paneEscape(event: KeyboardEvent<HTMLElement>, back: () => void) {
  if (event.key !== 'Escape' || event.defaultPrevented || event.nativeEvent.isComposing) return;
  // An open menu's or dialog's Escape bubbles here through React's tree.
  if (!event.currentTarget.contains(event.target as Node)) return;
  // The editor has its own uses for it: a selection, a suggestion, Vim's normal mode.
  if ((event.target as Element).closest('.monaco-editor')) return;
  event.preventDefault();
  back();
}

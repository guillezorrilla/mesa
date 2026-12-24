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

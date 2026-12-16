/** Puts the keyboard in what `session` shows: its chat's composer, else its terminal. */
export function focusSession(session: HTMLElement | null) {
  const fields = session?.querySelectorAll<HTMLElement>(
    '[data-session-input], .xterm-helper-textarea',
  );
  [...(fields ?? [])].find((field) => field.checkVisibility())?.focus();
}

/** Puts the keyboard in the panel `pane` shows, unless it is there already. */
export function focusPane(pane: HTMLElement | null) {
  const bodies = pane?.querySelectorAll<HTMLElement>('[data-panel-body]');
  const shown = [...(bodies ?? [])].find((body) => body.checkVisibility());
  if (!shown?.contains(document.activeElement)) shown?.focus();
}

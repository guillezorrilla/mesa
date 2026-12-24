/** Puts the keyboard in what `session` shows: its chat's composer, else its terminal. */
export function focusSession(session: HTMLElement | null) {
  const fields = session?.querySelectorAll<HTMLElement>(
    '[data-session-input], .xterm-helper-textarea',
  );
  [...(fields ?? [])].find((field) => field.checkVisibility())?.focus();
}

/** Puts the keyboard in what `part` of the pane shows, unless it is there already. */
export function focusPane(pane: HTMLElement | null, part?: 'area' | 'column') {
  const within = part ? pane?.querySelector(`[data-part="${part}"]`) : pane;
  const bodies = within?.querySelectorAll<HTMLElement>('[data-panel-body]');
  const shown = [...(bodies ?? [])].find((body) => body.checkVisibility());
  if (shown?.contains(document.activeElement)) return;
  // A file's editor types where its own field has the keyboard.
  const editor = shown?.querySelector<HTMLElement>(
    '.monaco-editor .native-edit-context, .monaco-editor textarea.inputarea',
  );
  (editor ?? shown)?.focus();
}

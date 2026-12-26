/** Puts the keyboard in the panel body shown in `within`, unless it is there already. */
export function focusPanelBody(within: Element | null | undefined) {
  const bodies = within?.querySelectorAll<HTMLElement>('[data-panel-body]');
  const shown = [...(bodies ?? [])].find((body) => body.checkVisibility());
  if (shown?.contains(document.activeElement)) return;
  // A file's editor types where its own field has the keyboard.
  const editor = shown?.querySelector<HTMLElement>(
    '.monaco-editor .native-edit-context, .monaco-editor textarea.inputarea',
  );
  (editor ?? shown)?.focus();
}

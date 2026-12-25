/** `target` takes what is typed, so a key pressed there is text and no shortcut. */
export const typing = (target: EventTarget | null) =>
  target instanceof HTMLElement &&
  Boolean(
    target.closest('input:not([type=checkbox], [type=range]), textarea, select, [contenteditable]'),
  );

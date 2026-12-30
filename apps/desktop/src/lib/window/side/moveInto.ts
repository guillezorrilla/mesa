/** Moves a live `node` to `parent`, in another page too, with its scroll and its focus. */
export function moveInto(node: HTMLElement, parent: HTMLElement) {
  if (node.parentNode === parent) return;
  const at = document.activeElement;
  const scrolled = [...node.querySelectorAll('*')]
    .filter((each) => each.scrollTop || each.scrollLeft)
    .map((each) => ({ each, top: each.scrollTop, left: each.scrollLeft }));
  const held = at instanceof HTMLElement && node.contains(at) ? at : undefined;
  parent.append(node);
  for (const { each, top, left } of scrolled) {
    each.scrollTop = top;
    each.scrollLeft = left;
  }
  held?.focus({ preventScroll: true });
}

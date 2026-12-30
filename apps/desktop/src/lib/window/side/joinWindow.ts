import { hasModal, LOCK } from '../useModalOpen';
import { mirrorLook } from './mirrorLook';

/** On the root of both pages while they are joined (style.css). */
const JOINED = 'data-joined';
/** What Radix and react-remove-scroll hear on the document while a dialog or a menu is open. */
const HEARD = ['wheel', 'touchmove', 'focusin', 'focusout'] as const;

/**
 * Makes `side`, a blank window this page opened, ready for a live part of this page: it looks the
 * same, and what the part's code takes from the global `document` holds there too. Resolves how to
 * undo it, once its stylesheets are in; `signal` gives it up before that.
 */
export async function joinWindow(side: Window, signal: AbortSignal): Promise<() => void> {
  const page = side.document;
  // React makes a part's elements with the page they are in: made here, they stay `instanceof` ours.
  page.createElement = document.createElement.bind(document) as typeof page.createElement;
  page.createElementNS = document.createElementNS.bind(document) as typeof page.createElementNS;

  const look = await mirrorLook(page, signal);
  document.documentElement.setAttribute(JOINED, '');

  // Radix keeps its focus by `document.activeElement`: while the side window has the keyboard, that is its.
  const native = Object.getOwnPropertyDescriptor(Document.prototype, 'activeElement');
  Object.defineProperty(document, 'activeElement', {
    configurable: true,
    get: () => {
      const at = page.hasFocus() ? page.activeElement : native?.get?.call(document);
      return at === page.body ? document.body : at;
    },
  });

  // A dialog in the side window neither holds this page's scroll nor takes its focus back.
  const root = document.documentElement;
  const apart = (event: Event) => {
    if (document.body.hasAttribute(LOCK) && !hasModal()) event.stopPropagation();
  };
  for (const name of HEARD) root.addEventListener(name, apart);

  return () => {
    look();
    root.removeAttribute(JOINED);
    for (const name of HEARD) root.removeEventListener(name, apart);
    Reflect.deleteProperty(document, 'activeElement');
    // Radix puts this back only in the page its last layer was in.
    if (!hasModal()) document.body.style.pointerEvents = '';
  };
}

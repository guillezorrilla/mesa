import { type UIEvent, useState } from 'react';

/** Which ends of a scrolling box hide something, for the rules that say so: put `ref` and `onScroll` on it. */
export function useScrollEnds() {
  const [ends, setEnds] = useState({ above: false, below: false });
  const look = (box: HTMLElement) => {
    const above = box.scrollTop > 1;
    const below = box.scrollTop + box.clientHeight < box.scrollHeight - 1;
    setEnds((was) => (was.above === above && was.below === below ? was : { above, below }));
  };
  // A ref that watches, not an effect: a dialog's box is there only after its portal is.
  const ref = (box: HTMLElement | null) => {
    if (!box) return;
    // An observer hears only the window it was made in, which may not be the app's.
    const { ResizeObserver } = box.ownerDocument.defaultView ?? window;
    const sizes = new ResizeObserver(() => look(box));
    const watch = () => {
      for (const each of [box, ...box.children]) sizes.observe(each);
    };
    const children = new MutationObserver(watch);
    children.observe(box, { childList: true });
    watch();
    return () => {
      sizes.disconnect();
      children.disconnect();
    };
  };
  return { ref, onScroll: (event: UIEvent<HTMLElement>) => look(event.currentTarget), ...ends };
}

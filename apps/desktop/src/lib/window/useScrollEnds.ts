import { useEffect, useEffectEvent, useRef, useState } from 'react';

/** Which ends of a scrolling box hide something, for the rules that say so: `ref` and `look`, its onScroll. */
export function useScrollEnds<Box extends HTMLElement = HTMLDivElement>() {
  const ref = useRef<Box>(null);
  const [ends, setEnds] = useState({ above: false, below: false });
  const look = () => {
    const box = ref.current;
    if (!box) return;
    const above = box.scrollTop > 1;
    const below = box.scrollTop + box.clientHeight < box.scrollHeight - 1;
    setEnds((was) => (was.above === above && was.below === below ? was : { above, below }));
  };
  const onResize = useEffectEvent(look);
  useEffect(() => {
    const box = ref.current;
    if (!box) return;
    const seen = new ResizeObserver(() => onResize());
    seen.observe(box);
    for (const child of box.children) seen.observe(child);
    return () => seen.disconnect();
  }, []);
  return { ref, look, ...ends };
}

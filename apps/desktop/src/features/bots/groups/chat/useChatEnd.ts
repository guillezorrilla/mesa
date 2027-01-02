import { useLayoutEffect, useRef, useState } from 'react';

const NEAR = 40;

/**
 * Keeps a chat at its end as it grows, and where the person scrolled up, there: `fresh` says that
 * something came since. `first` and `last` are its oldest and newest rows; older ones put before
 * them leave what is read in its place.
 */
export function useChatEnd(first: string | undefined, last: string) {
  const view = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const held = useRef({ first, last, fromEnd: 0 });
  const [away, setAway] = useState(false);
  const [fresh, setFresh] = useState(false);
  const toEnd = () => {
    if (view.current) view.current.scrollTop = view.current.scrollHeight;
    setAway(false);
    setFresh(false);
  };
  const onScroll = () => {
    const el = view.current;
    if (!el) return;
    const fromEnd = el.scrollHeight - el.scrollTop;
    held.current.fromEnd = fromEnd;
    const up = fromEnd - el.clientHeight > NEAR;
    setAway(up);
    if (!up) setFresh(false);
  };
  useLayoutEffect(() => {
    const el = view.current;
    const before = held.current;
    if (el && away && before.first !== first) el.scrollTop = el.scrollHeight - before.fromEnd;
    if (away && before.last !== last) setFresh(true);
    held.current = { ...before, first, last };
  }, [first, last, away]);
  useLayoutEffect(() => {
    const el = view.current;
    if (!el || away) return;
    const stay = () => {
      el.scrollTop = el.scrollHeight;
    };
    stay();
    const grown = new ResizeObserver(stay);
    grown.observe(el);
    if (list.current) grown.observe(list.current);
    return () => grown.disconnect();
  }, [away]);
  return { view, list, away, fresh, onScroll, toEnd };
}

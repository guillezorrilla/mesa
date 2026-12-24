import { type RefObject, useEffect, useEffectEvent, useState } from 'react';
import { findRanges } from './findRanges';

const ALL = 'mesa-find';
const CURRENT = 'mesa-find-current';

/** Marks `ranges` over the text without a change to it (style.css), `current` apart. */
function mark(ranges: readonly Range[], current: Range | undefined) {
  if (typeof Highlight === 'undefined') return;
  CSS.highlights.set(ALL, new Highlight(...ranges));
  CSS.highlights.set(CURRENT, current ? new Highlight(current) : new Highlight());
}
const unmark = () => {
  if (typeof Highlight === 'undefined') return;
  CSS.highlights.delete(ALL);
  CSS.highlights.delete(CURRENT);
};

/** What the find bar looks for in the text drawn in `article`, and the match it is on. */
export function useFind(article: RefObject<HTMLElement | null>) {
  const [open, setOpen] = useState<{ asked: number }>();
  const [query, setQuery] = useState('');
  /** `goes` when the person asked, so the text moves to the match; not when the text changed. */
  const [looked, setLooked] = useState<{ ranges: readonly Range[]; goes: boolean }>({
    ranges: [],
    goes: false,
  });
  const found = looked.ranges;
  const [index, setIndex] = useState(0);
  const at = found.length ? index % found.length : 0;
  const current = open && found[at];
  const wanted = open ? query : '';
  const look = useEffectEvent((goes: boolean) => {
    if (article.current) setLooked({ ranges: findRanges(article.current, wanted), goes });
  });
  useEffect(() => {
    look(true);
    if (!wanted || !article.current) return;
    // The text changes as the file does, a code block's as it gets its colours, and with a fold.
    const observer = new MutationObserver(() => look(false));
    observer.observe(article.current, {
      childList: true,
      subtree: true,
      characterData: true,
      attributeFilter: ['open'],
    });
    return () => observer.disconnect();
  }, [article, wanted]);
  useEffect(() => {
    mark(found, current);
    return unmark;
  }, [found, current]);
  useEffect(() => {
    if (looked.goes) current?.startContainer.parentElement?.scrollIntoView({ block: 'nearest' });
  }, [looked, current]);
  return {
    open,
    query,
    /** The match it is on, from 1, and how many there are. */
    place: found.length ? at + 1 : 0,
    count: found.length,
    /** Opens the bar, or puts the keyboard back in it. */
    show: () => setOpen((last) => ({ asked: (last?.asked ?? 0) + 1 })),
    close: () => setOpen(undefined),
    look: (next: string) => {
      setQuery(next);
      setIndex(0);
    },
    step: (by: 1 | -1) => {
      setIndex(found.length ? (at + by + found.length) % found.length : 0);
      setLooked({ ranges: found, goes: true });
    },
  };
}
export type Find = ReturnType<typeof useFind>;

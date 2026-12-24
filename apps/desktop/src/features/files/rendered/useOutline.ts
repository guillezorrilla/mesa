import { type RefObject, useLayoutEffect, useState } from 'react';

export type Heading = { text: string; level: number; element: HTMLElement };

const HEADINGS = 'h1, h2, h3, h4, h5, h6';
export const headingsOf = (article: HTMLElement): Heading[] =>
  [...article.querySelectorAll<HTMLElement>(HEADINGS)].map((element) => ({
    element,
    level: Number(element.tagName.slice(1)),
    text: element.textContent ?? '',
  }));

/** How GitHub names a heading in a link to it. */
const slug = (text: string) =>
  text
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .replace(/\s/g, '-');

/** The heading that `#fragment` names; a second one of the same words ends in -1. */
export function headingAt(headings: readonly Heading[], fragment: string) {
  const seen = new Map<string, number>();
  return headings.find(({ text }) => {
    const name = slug(text);
    const times = seen.get(name) ?? 0;
    seen.set(name, times + 1);
    return (times ? `${name}-${times}` : name) === fragment.toLowerCase();
  });
}

/** The headings drawn in `article` for `text`, and the one being read. */
export function useOutline(
  scroller: RefObject<HTMLElement | null>,
  article: RefObject<HTMLElement | null>,
  text: string,
) {
  const [headings, setHeadings] = useState<readonly Heading[]>([]);
  const [current, setCurrent] = useState(-1);
  const read = (from: readonly Heading[]) => {
    const top = scroller.current?.getBoundingClientRect().top ?? 0;
    // The last one that is at the top, or above it; the first one over what comes before it.
    const below = from.findIndex(({ element }) => element.getBoundingClientRect().top > top + 32);
    setCurrent(Math.max(0, (below < 0 ? from.length : below) - 1));
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: another text has other headings.
  useLayoutEffect(() => {
    const drawn = article.current ? headingsOf(article.current) : [];
    setHeadings(drawn);
    read(drawn);
  }, [text]);
  return { headings, current, onScroll: () => read(headings) };
}

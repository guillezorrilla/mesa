import { createElement, Fragment, type ReactNode } from 'react';

/** The elements that are kept, all of them text and tables; what others hold is kept without them. */
const KEPT = new Set(
  (
    'a abbr b blockquote br caption code dd del div dl dt em figcaption figure h1 h2 h3 h4 h5 h6 hr i ' +
    'ins kbd li mark ol p pre s samp small span strong sub sup table tbody td tfoot th thead tr u ul var'
  ).split(' '),
);
/** Those dropped with all they hold. */
const DROPPED = new Set(
  'script style template noscript iframe object embed svg math form select textarea button video audio canvas head title'.split(
    ' ',
  ),
);
const EMPTY = new Set(['br', 'hr']);
/** Text between a table's rows is only its indentation, and React refuses it there. */
const TABLES = new Set(['table', 'thead', 'tbody', 'tfoot', 'tr']);
/** Deeper than this is made to break a page, not to be read. */
const DEEPEST = 100;

const span = (element: Element, name: string) =>
  Math.min(1000, Number.parseInt(element.getAttribute(name) ?? '', 10)) || undefined;

function drawn(parent: ParentNode, depth: number): ReactNode[] {
  if (depth > DEEPEST) return [parent.textContent];
  return [...parent.childNodes].map((node, index) => {
    if (node.nodeType === 3) return node.nodeValue;
    if (!(node instanceof Element)) return null;
    const name = node.localName;
    if (DROPPED.has(name)) return null;
    if (name === 'img') return node.getAttribute('alt');
    if (EMPTY.has(name)) return createElement(name, { key: index });
    const held = drawn(node, depth + 1);
    const children = TABLES.has(name) ? held.filter((each) => typeof each !== 'string') : held;
    if (!KEPT.has(name)) return createElement(Fragment, { key: index }, ...children);
    return createElement(
      // A link would go where the file says: it is only its words.
      name === 'a' ? 'span' : name,
      { key: index, colSpan: span(node, 'colspan'), rowSpan: span(node, 'rowspan') },
      ...children,
    );
  });
}

/**
 * HTML of a file nobody vouches for, as its text and tables. It is read in a document of its own,
 * where no script runs and nothing loads, and made again from elements that do nothing: no address,
 * style, handler or other attribute of it is carried over.
 */
export const InertHtml = ({ html }: { html: string }) =>
  drawn(new DOMParser().parseFromString(html, 'text/html').body, 0);

/** Whether anything of `html` is left to read. */
export const readsAs = (html: string) => {
  const { body } = new DOMParser().parseFromString(html, 'text/html');
  for (const element of body.querySelectorAll([...DROPPED].join(','))) element.remove();
  return Boolean(body.textContent?.trim() || body.querySelector('img[alt]'));
};

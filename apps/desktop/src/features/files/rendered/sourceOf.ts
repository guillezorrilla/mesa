/** An element that says where in the text it comes from (MarkdownView, `sourced`). */
const placed = (node: Node | null) =>
  (node instanceof Element ? node : node?.parentElement)?.closest<HTMLElement>('[data-from]') ??
  undefined;
const startOf = (element: HTMLElement) => Number(element.dataset.from);
const endOf = (element: HTMLElement) => Number(element.dataset.to);

/** Taken whole when a selection ends inside it, as a part of its source would not read as Markdown. */
const WHOLE = 'code, del, em, pre, span, strong, table';

/** Where in `text` the place `offset` of the text node `node` is, as near as its element tells. */
function exact(text: string, node: Text, offset: number, element: HTMLElement) {
  // The words right in the element are its own; those of a coloured code block are in pieces.
  const own = node.parentNode === element;
  const words = own ? node.data : (element.textContent ?? '');
  const before = own ? placedBefore(node) : undefined;
  const from = before ? endOf(before) : startOf(element);
  const at = text.slice(0, endOf(element)).indexOf(words, from);
  if (at < 0) return undefined;
  if (own) return at + offset;
  const range = document.createRange();
  range.setStart(element, 0);
  range.setEnd(node, offset);
  return at + range.toString().length;
}
const placedBefore = (node: Node) => {
  let before = node.previousSibling;
  while (before && !(before instanceof HTMLElement && before.dataset.from))
    before = before.previousSibling;
  return before as HTMLElement | undefined;
};

/** The elements below `common` that `node` is in, the outermost first. */
function insideOf(node: Node, common: Node) {
  const all: HTMLElement[] = [];
  let each = placed(node);
  while (each && each !== common && common.contains(each)) {
    all.unshift(each);
    each = placed(each.parentElement);
  }
  return all;
}

/** The source in `text` of what `range` selects of its rendered text. */
export function sourceOf(range: Range, text: string) {
  const { commonAncestorContainer: common, startContainer: start, endContainer: end } = range;
  const around = placed(common);
  // All of an element goes with its marks: a heading's, a list item's, bold words'.
  if (around && around.textContent?.trim() === range.toString().trim())
    return text.slice(startOf(around), endOf(around));
  const startsWith = (element: HTMLElement) => {
    const before = document.createRange();
    before.setStart(element, 0);
    before.setEnd(start, range.startOffset);
    return !before.toString().trim();
  };
  const first = insideOf(start, common).find(
    (element) => element.matches(WHOLE) || startsWith(element),
  );
  const last = insideOf(end, common).find((element) => element.matches(WHOLE));
  const place = (node: Node, offset: number) => {
    const element = placed(node);
    return element && node instanceof Text ? exact(text, node, offset, element) : undefined;
  };
  const from = first ? startOf(first) : place(start, range.startOffset);
  const to = last ? endOf(last) : place(end, range.endOffset);
  const [head, tail] = [placed(start), placed(end)];
  if (!head || !tail) return range.toString();
  return text.slice(from ?? startOf(head), to ?? endOf(tail)).trim();
}

const lineAt = (text: string, offset: number) => text.slice(0, offset).split('\n').length;

/** The line of `text` that what is drawn at `target` starts on. */
export function lineOf(target: EventTarget | null, text: string) {
  const element = target instanceof Node ? placed(target) : undefined;
  return element && lineAt(text, startOf(element));
}

const blocksOf = (article: HTMLElement) =>
  [...article.querySelectorAll<HTMLElement>('[data-from]')].filter(
    (element) => !element.matches('code, del, em, span, strong'),
  );

/** The line of `text` drawn first in what `scroller` shows of `article`. */
export function topLine(scroller: HTMLElement, article: HTMLElement, text: string) {
  const top = scroller.getBoundingClientRect().top;
  const first = blocksOf(article).find((block) => block.getBoundingClientRect().bottom > top + 8);
  return first && lineAt(text, startOf(first));
}

/** Scrolls to the last block that starts at `line` of `text` or before it. */
export function showLine(article: HTMLElement, text: string, line: number) {
  const at =
    text
      .split('\n')
      .slice(0, line - 1)
      .join('\n').length + (line > 1 ? 1 : 0);
  blocksOf(article)
    .filter((block) => startOf(block) <= at)
    .at(-1)
    ?.scrollIntoView({ block: 'start' });
}

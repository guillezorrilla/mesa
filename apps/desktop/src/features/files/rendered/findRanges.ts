const BLOCK = 'p, li, pre, td, th, h1, h2, h3, h4, h5, h6, blockquote, div';

/** Every place in `root` that reads `query`, in any case, also across a link or bold words. */
export function findRanges(root: HTMLElement, query: string): Range[] {
  if (!query) return [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes: { node: Text; from: number }[] = [];
  let text = '';
  let block: Element | null | undefined;
  for (let node = walker.nextNode() as Text | null; node; node = walker.nextNode() as Text | null) {
    const inside = node.parentElement?.closest(BLOCK);
    // Words of two blocks never read as one.
    if (block && inside !== block) text += '\n';
    block = inside;
    nodes.push({ node, from: text.length });
    text += node.data;
  }
  // The same length as the text, which a lower case of its own may not have.
  const lower = [...text]
    .map((each) => (each.toLowerCase().length === each.length ? each.toLowerCase() : each))
    .join('');
  const wanted = query.toLowerCase();
  const place = (at: number, end: boolean) => {
    const holds = nodes.filter(({ from }) => (end ? from < at : from <= at)).at(-1);
    return holds && { node: holds.node, offset: Math.min(at - holds.from, holds.node.length) };
  };
  const found: Range[] = [];
  for (let at = lower.indexOf(wanted); at >= 0; at = lower.indexOf(wanted, at + wanted.length)) {
    const start = place(at, false);
    const end = place(at + wanted.length, true);
    if (!start || !end) continue;
    const range = document.createRange();
    range.setStart(start.node, start.offset);
    range.setEnd(end.node, end.offset);
    found.push(range);
  }
  return found;
}

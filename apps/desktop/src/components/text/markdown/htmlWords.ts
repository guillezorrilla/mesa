type Node = { type: string; value?: string; children?: Node[] };

/**
 * A remark plugin: a block written as HTML is a paragraph of its words, with no tags and no comments,
 * so that nothing someone said is left out. HTML within a line is tags alone, and its words stay.
 */
export const htmlWords = () => (tree: object) => {
  const visit = (node: Node) => {
    node.children = node.children?.map((child) => {
      const words = child.type === 'html' ? said(child.value ?? '') : '';
      if (words) return { type: 'paragraph', children: [{ type: 'text', value: words }] };
      visit(child);
      return child;
    });
  };
  visit(tree as Node);
};

/** Parsed apart from the page, where nothing runs or loads. */
const said = (html: string) =>
  new DOMParser().parseFromString(html, 'text/html').documentElement.textContent?.trim() ?? '';

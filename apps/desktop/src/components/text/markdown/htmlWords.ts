type Node = { type: string; value?: string; children?: Node[] };

/**
 * A remark plugin: a block written as HTML is a paragraph of its words, with no tags and no comments,
 * so that nothing someone said is left out. HTML within a line is tags alone, and its words stay. What
 * only looks like a tag, such as <ip> or List<String>, stays as written.
 */
export const htmlWords = () => (tree: object) => {
  const visit = (node: Node) => {
    node.children = node.children?.map((child) => {
      const html = child.type === 'html' ? (child.value ?? '') : '';
      const words = noTag(html) ? html : said(html);
      const text = { type: 'text', value: words };
      if (words) return BLOCKS.has(node.type) ? { type: 'paragraph', children: [text] } : text;
      visit(child);
      return child;
    });
  };
  visit(tree as Node);
};

/** Parsed apart from the page, where nothing runs or loads. */
const said = (html: string) =>
  new DOMParser().parseFromString(html, 'text/html').documentElement.textContent?.trim() ?? '';

/** What holds blocks; in the rest a text is itself. */
const BLOCKS = new Set(['root', 'blockquote', 'listItem', 'footnoteDefinition']);

/** Whether `html` has a tag that HTML does not. */
const noTag = (html: string) =>
  [...html.matchAll(/<\/?([a-z][\w-]*)/gi)].some(
    ([, name = '']) =>
      name.includes('-') || document.createElement(name) instanceof HTMLUnknownElement,
  );

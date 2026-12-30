type Node = { type: string; value?: string; children?: Node[] };

/**
 * A remark plugin: a block written as HTML is a paragraph of its words, with no tags and no comments,
 * so that nothing someone said is left out. HTML within a line is tags alone, and its words stay. What
 * only looks like a tag, such as <ip> or List<String>, stays as written.
 */
export const htmlWords = () => (tree: object) => {
  const visit = (node: Node) => {
    node.children = node.children?.map((child) => {
      const words = child.type === 'html' ? said(placeheld(child.value ?? '')) : '';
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

/** `html` without its comments, a tag that HTML does not have, such as <ip>, as text. */
const placeheld = (html: string) =>
  html
    .replace(/<!--[\s\S]*?(-->|$)/g, '')
    .replace(/<([a-z][\w-]*)>/gi, (tag, name: string) =>
      !DRAWN.has(name) &&
      (name.includes('-') || document.createElement(name) instanceof HTMLUnknownElement)
        ? `&lt;${name}&gt;`
        : tag,
    );

/** Tags of a drawing, which are HTML's only inside one. */
const DRAWN = new Set(['svg', 'g', 'path', 'defs']);

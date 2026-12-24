type Quoted = {
  type: string;
  value?: string;
  children?: Quoted[];
  data?: { hProperties?: Record<string, string> };
};

const MARK = /^\[!(note|tip|important|warning|caution)\][+-]?[ \t]*([^\n]*)(?:\n|$)/i;

/** A remark plugin: a quote that starts with `[!NOTE]`, or another of the five, is marked as that callout. */
export const callouts = () => (tree: object) => {
  const visit = (node: Quoted) => {
    node.children?.forEach(visit);
    const [first] = node.children ?? [];
    const [words, ...rest] = first?.children ?? [];
    if (node.type !== 'blockquote' || first?.type !== 'paragraph' || words?.type !== 'text') return;
    const mark = MARK.exec(words.value ?? '');
    // Words with their own marks after it on its line: it stays the quote it is.
    if (!mark || (!mark[0].endsWith('\n') && rest.length && rest[0]?.type !== 'break')) return;
    words.value = words.value?.slice(mark[0].length);
    if (!words.value) first.children = rest[0]?.type === 'break' ? rest.slice(1) : rest;
    if (!first.children?.length) node.children = node.children?.slice(1);
    const [, kind = '', title = ''] = mark;
    node.data = { hProperties: { dataCallout: kind.toLowerCase(), dataTitle: title } };
  };
  visit(tree as Quoted);
};

import { createContext, type ReactNode, use } from 'react';

/** How a caller draws what a Markdown text names; each returns a falsy value for one it leaves as it is. */
export type MarkdownParts = {
  math?: (text: string, display: boolean) => ReactNode;
  table?: (children: ReactNode) => ReactNode;
  wrap?: boolean;
  onWrap?: () => void;
  link?: (href: string, children: ReactNode) => ReactNode;
  code?: (text: string) => ReactNode;
  image?: (src: string, alt: string) => ReactNode;
  /** A code block of a language that is drawn, not read. */
  block?: (code: string, language: string) => ReactNode;
  /** Gives each code block a Copy button, which hands it its text. */
  onCopyCode?: (code: string) => void;
};

/** One value for every element, so an element keeps its place while the text around it changes. */
export const MarkdownPartsContext = createContext<MarkdownParts>({});

export const useMarkdownParts = () => use(MarkdownPartsContext);

export type Node = {
  type?: string;
  value?: string;
  tagName?: string;
  properties?: Record<string, unknown>;
  children?: Node[];
  position?: { start: { offset?: number }; end: { offset?: number } };
};

/** The text a parsed element holds, its children's joined. */
export const textOf = (node: Node | undefined): string =>
  node?.value ?? (node?.children ?? []).map(textOf).join('');

/** Where an element's source is in the text, for a `sourced` one. */
type Sourced = { 'data-from'?: number; 'data-to'?: number };
export const placeOf = (props: object): Sourced => {
  const { 'data-from': from, 'data-to': to } = props as Sourced;
  return { 'data-from': from, 'data-to': to };
};

/** A rehype plugin that says of each element where its source starts and ends. */
export const sourced = () => (tree: Node) => {
  const visit = (node: Node) => {
    const { start, end } = node.position ?? {};
    if (node.type === 'element' && start && end)
      node.properties = { ...node.properties, dataFrom: start.offset, dataTo: end.offset };
    node.children?.forEach(visit);
  };
  visit(tree);
};
